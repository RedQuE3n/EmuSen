pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Effects
import QtQuick.Shapes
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
            readonly property Item firstButton: actionButtons.visible ? playButton : null
            property Item firstQuickConsole: null
            property Item firstFavMini: null
            readonly property Item firstQuickItem: firstQuickConsole && firstQuickConsole.visible ? firstQuickConsole : (firstFavMini && firstFavMini.visible ? firstFavMini : null)
            readonly property Item currentTile: tiles.count > 0 ? tiles.itemAt(Math.min(root.current, tiles.count - 1)) : null
            readonly property bool resuming: Session.hasGame && root.currentTile !== null && root.currentTile.key === Session.key
            readonly property int helpKind: root.resuming ? Help.Continue : Help.Game
            readonly property bool useShaderEffects: GraphicsInfo.api !== GraphicsInfo.Software
            readonly property int heroStatesCount: root.currentTile ? root.currentTile.statesCount : 0
            readonly property bool heroHasResume: root.resuming || root.heroStatesCount > 0
            readonly property bool heroFavourite: root.currentTile ? root.currentTile.favourite : false
            readonly property string heroTitle: root.resuming ? Session.title : root.currentTile?.title ?? (Library.consoles.count === 0 ? Words.addFolder : Words.noRecent)
            readonly property string heroConsoleName: root.resuming ? Session.console : (root.currentTile ? root.currentTile.consoleName : "")
            readonly property string heroCoreName: root.resuming ? (Session.engineName.length > 0 ? Session.engineName : (root.currentTile ? root.currentTile.engineName : "")) : (root.currentTile ? root.currentTile.engineName : "")
            readonly property bool heroCoreLibretro: root.resuming ? (Session.engineName.length > 0 ? Session.libretro : (root.currentTile ? root.currentTile.libretro : false)) : (root.currentTile ? root.currentTile.libretro : false)
            readonly property bool heroIsRecent: root.resuming || (root.currentTile !== null && root.currentTile.played)
            readonly property string heroMarquee: root.currentTile ? root.currentTile.marquee : ""
            readonly property bool showMarquee: root.heroMarquee.length > 0 && heroMarqueeImg.status === Image.Ready
            readonly property string heroYearText: root.currentTile && root.currentTile.year > 0 ? root.currentTile.year.toString() : ""
            readonly property string heroGenreText: root.currentTile ? root.currentTile.genre : ""
            readonly property string heroPlayersText: root.currentTile ? root.currentTile.playersWords : ""
            readonly property string heroPlayedText: root.resuming ? Words.heroPlayed(Session.played) : (root.currentTile ? root.currentTile.heroPlayedWords : "")
            readonly property string heroMetaText: Words.line([root.heroYearText, root.heroGenreText, root.heroPlayersText, root.heroPlayedText])
            readonly property string heroDescription: root.currentTile ? root.currentTile.description : ""
            readonly property string heroBox3d: root.currentTile ? root.currentTile.box3d : ""
            readonly property string heroCover: root.currentTile ? root.currentTile.cover : ""
            readonly property string heroPicture: root.currentTile ? (root.currentTile.hero.length > 0 ? root.currentTile.hero : (root.currentTile.miximage.length > 0 ? root.currentTile.miximage : root.currentTile.cover)) : ""
            readonly property bool previewIsVideo: root.resuming || (Library.playVideos && (Library.previewShowing || (root.currentTile !== null && root.currentTile.video.length > 0)))
            readonly property real heroLeftW: heroMedia.visible ? Math.max(460 * design.unit, Math.min(900 * design.unit, heroMedia.x - 136 * design.unit)) : Math.min(980 * design.unit, root.width - 192 * design.unit)
            readonly property color accentHairline: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 148 / 255)
            readonly property color glassStroke: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 56 / 255)
            readonly property color eyebrowBg: ink.isLight ? "#E8FFF8F3" : "#D611131C"
            readonly property color eyebrowBorder: ink.isLight ? Qt.rgba(43 / 255, 29 / 255, 63 / 255, 0.22) : Qt.rgba(246 / 255, 231 / 255, 216 / 255, 0.22)
            readonly property color eyebrowInk: ink.isLight ? Tokens.textStrong : Tokens.accent
            readonly property color panelFill: ink.isLight ? "#EBFFF8F3" : "#ED11131C"
            readonly property color panelBorder: ink.isLight ? Qt.rgba(43 / 255, 29 / 255, 63 / 255, 0.16) : Qt.rgba(1, 1, 1, 0.10)
            readonly property color chipFill: ink.isLight ? "#FFFBF7" : "#181C2B"
            readonly property color chipBorder: ink.isLight ? Qt.rgba(43 / 255, 29 / 255, 63 / 255, 0.18) : Qt.rgba(1, 1, 1, 0.12)
            readonly property color secondaryPillFill: ink.isLight ? "#E8FFF8F3" : "#D6151826"
            readonly property color secondaryPillOutline: ink.isLight ? Qt.rgba(43 / 255, 29 / 255, 63 / 255, 0.36) : Qt.rgba(246 / 255, 231 / 255, 216 / 255, 0.24)
            readonly property color successInk: ink.isLight ? "#0F5132" : "#5CE0B8"
            readonly property color successDot: "#45C49E"
            readonly property color stillDot: "#F0B45A"
            readonly property color successBg: ink.isLight ? "#F2E8FAF2" : "#E00A221E"
            readonly property color successEdge: ink.isLight ? Qt.rgba(15 / 255, 81 / 255, 50 / 255, 0.42) : Qt.rgba(69 / 255, 196 / 255, 158 / 255, 0.48)
            readonly property color roseBg: ink.isLight ? "#A43758" : "#F3C9D2"
            readonly property color roseRestBg: ink.isLight ? "#E8FFF8F3" : Qt.rgba(243 / 255, 201 / 255, 210 / 255, 0.18)
            readonly property color roseBorder: ink.isLight ? Qt.rgba(164 / 255, 55 / 255, 88 / 255, 0.48) : Qt.rgba(243 / 255, 201 / 255, 210 / 255, 0.52)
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
            readonly property color heroAccent: root.hues.length > 0 ? Qt.hsla((((root.hues[0] % 360) + 360) % 360) / 360, 0.86, 0.62, 1) : Tokens.coronaColor
            readonly property color heroSecondary: root.hues.length > 1 ? Qt.hsla((((root.hues[1] % 360) + 360) % 360) / 360, 0.80, 0.58, 1) : root.heroAccent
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
                            below: root.firstButton ?? root.currentTile ?? (allGamesChip.visible ? allGamesChip : (root.firstQuickItem ?? (openCollectionsLink.visible ? openCollectionsLink : null)))
                        }
                        Binding {
                            target: status.search
                            property: "focus"
                            value: tiles.count === 0
                        }
                    }
                    // Hero stage: left glass eyebrow + marquee/display title + metadata/auto-save + blurb + 4 actions, right 16:9 video/still stage + overlapping 3D box.
                    Item {
                        objectName: "arrivalMain"
                        anchors.fill: parent
                        opacity: encore.mainOpacity
                        transform: Translate { x: encore.mainX * design.unit }
                        Rectangle {
                            id: eyebrowPill
                            objectName: "eyebrowPill"
                            x: 96 * design.unit
                            y: 150 * design.unit
                            visible: eyebrow.text.length > 0
                            width: Math.min(root.heroLeftW, eyebrowRow.implicitWidth + 28 * design.unit)
                            height: 34 * design.unit
                            radius: height / 2
                            color: root.eyebrowBg
                            border.width: 1 * design.unit
                            border.color: root.eyebrowBorder
                            Row {
                                id: eyebrowRow
                                x: 14 * design.unit
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 7 * design.unit
                                Rectangle {
                                    id: eyebrowDot
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 8 * design.unit
                                    height: 8 * design.unit
                                    radius: 4 * design.unit
                                    color: root.successDot
                                }
                                Line {
                                    id: eyebrow
                                    objectName: "eyebrow"
                                    unit: design.unit
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: Math.min(implicitWidth, Math.max(40 * design.unit, root.heroLeftW - 28 * design.unit - eyebrowDot.width - eyebrowCoreSymbol.width - (eyebrowCoreSuffix.visible ? eyebrowCoreSuffix.implicitWidth : 0) - 28 * design.unit))
                                    text: root.currentTile !== null ? Words.line([root.heroIsRecent ? Words.continuePlaying : Words.homeFeatured, root.heroConsoleName, root.heroCoreName]) : ""
                                    capitalization: Font.AllUppercase
                                    color: root.eyebrowInk
                                    elide: Text.ElideRight
                                    size: 13.5
                                    weight: Font.DemiBold
                                    spacing: 0.08 * 13.5
                                }
                                CoreSymbol {
                                    id: eyebrowCoreSymbol
                                    objectName: "eyebrowCoreSymbol"
                                    anchors.verticalCenter: parent.verticalCenter
                                    visible: root.heroCoreName.length > 0
                                    name: root.heroCoreName
                                    libretro: root.heroCoreLibretro
                                    side: 13.5
                                    unit: design.unit
                                    fallbackInk: root.eyebrowInk
                                    cut: ink.isLight ? "#FFF8F3" : "#11131C"
                                }
                                Line {
                                    id: eyebrowCoreSuffix
                                    objectName: "eyebrowCoreSuffix"
                                    unit: design.unit
                                    anchors.verticalCenter: parent.verticalCenter
                                    visible: root.heroCoreName.length > 0
                                    text: Words.homeCoreSuffix
                                    capitalization: Font.AllUppercase
                                    color: root.eyebrowInk
                                    size: 13.5
                                    weight: Font.DemiBold
                                    spacing: 0.08 * 13.5
                                }
                            }
                        }
                        // Clear Logo marquee artwork or bounded 2-line display typography.
                        Item {
                            id: titleLine
                            objectName: "titleLine"
                            x: 96 * design.unit
                            y: eyebrowPill.y + eyebrowPill.height + 16 * design.unit
                            width: root.heroLeftW
                            height: root.showMarquee ? 104 * design.unit : Math.max(64 * design.unit, title.lineCount * title.lineHeight * design.unit)
                        }
                        Image {
                            id: heroMarqueeImg
                            objectName: "heroMarquee"
                            x: titleLine.x
                            y: titleLine.y
                            width: Math.min(540 * design.unit, titleLine.width)
                            height: 104 * design.unit
                            visible: root.showMarquee
                            source: root.heroMarquee
                            fillMode: Image.PreserveAspectFit
                            horizontalAlignment: Image.AlignLeft
                            verticalAlignment: Image.AlignVCenter
                            asynchronous: true
                        }
                        Line {
                            id: title
                            objectName: "title"
                            unit: design.unit
                            x: titleLine.x
                            y: titleLine.y + (titleLine.height - height) / 2
                            width: titleLine.width
                            visible: !root.showMarquee
                            text: root.heroTitle
                            color: root.heroTitleTint
                            wrapMode: Text.WordWrap
                            maximumLineCount: 2
                            elide: Text.ElideRight
                            lineHeightMode: Text.FixedHeight
                            lineHeight: 1.06 * 58
                            size: 58
                            weight: Font.Bold
                            spacing: -0.02 * 58
                        }
                        // Padded 1:1 gradient mask + drop shadow on RHI so glyphs and shadow stay unclipped and unstretched; Software keeps tinted text.
                        Loader {
                            id: titleGradientEffect
                            active: root.useShaderEffects && !root.showMarquee && title.text.length > 0
                            readonly property real pad: 24 * design.unit
                            x: title.x - pad
                            y: title.y - pad
                            width: title.width + 2 * pad
                            height: title.height + 2 * pad
                            sourceComponent: Item {
                                anchors.fill: parent
                                Rectangle {
                                    id: titleGradientFill
                                    x: titleGradientEffect.pad
                                    y: titleGradientEffect.pad
                                    width: title.width
                                    height: title.height
                                    visible: false
                                    layer.enabled: true
                                    gradient: Gradient {
                                        GradientStop { position: 0.18; color: "#FFFFFF" }
                                        GradientStop { position: 1.0; color: root.heroTitleTint }
                                    }
                                }
                                ShaderEffectSource {
                                    id: titleMaskSource
                                    sourceItem: title
                                    hideSource: true
                                    visible: false
                                    smooth: true
                                    textureSize: Qt.size(Math.max(1, Math.ceil(title.width * canvas.unit)), Math.max(1, Math.ceil(title.height * canvas.unit)))
                                }
                                Item {
                                    id: titleMaskedWrap
                                    anchors.fill: parent
                                    visible: false
                                    layer.enabled: true
                                    layer.smooth: true
                                    layer.textureSize: Qt.size(Math.max(1, Math.ceil(width * canvas.unit)), Math.max(1, Math.ceil(height * canvas.unit)))
                                    MultiEffect {
                                        x: titleGradientEffect.pad
                                        y: titleGradientEffect.pad
                                        width: title.width
                                        height: title.height
                                        source: titleGradientFill
                                        autoPaddingEnabled: false
                                        shadowEnabled: false
                                        maskEnabled: true
                                        maskSource: titleMaskSource
                                        maskThresholdMin: 0.5
                                        maskSpreadAtMin: 1.0
                                    }
                                }
                                MultiEffect {
                                    anchors.fill: parent
                                    source: titleMaskedWrap
                                    autoPaddingEnabled: false
                                    shadowEnabled: true
                                    shadowColor: Qt.rgba(0, 0, 0, 0.58)
                                    shadowBlur: 0.35
                                    shadowVerticalOffset: 4 * design.unit
                                }
                            }
                        }
                        // Hero metadata row with inline green Auto-Save Ready pill.
                        Flow {
                            id: heroMetaRow
                            objectName: "heroMetaRow"
                            x: 96 * design.unit
                            y: titleLine.y + titleLine.height + 14 * design.unit
                            width: titleLine.width
                            spacing: 12 * design.unit
                            Line {
                                id: facts
                                objectName: "facts"
                                unit: design.unit
                                width: Math.min(implicitWidth, heroMetaRow.width)
                                text: root.heroMetaText.length > 0 ? root.heroMetaText : (root.resuming ? (Device.clock.length >= 0 ? Words.playedFacts(Session.pausedSince, Session.played) : "") : (root.currentTile ? root.currentTile.facts : ""))
                                color: ink.overScene
                                elide: Text.ElideRight
                                size: 17
                                weight: Font.Normal
                            }
                            Rectangle {
                                id: heroAutoSaveBadge
                                objectName: "heroAutoSaveBadge"
                                visible: root.currentTile !== null && root.heroHasResume
                                width: Math.min(heroMetaRow.width, autoSaveDot.width + autoSaveWords.implicitWidth + 30 * design.unit)
                                height: 28 * design.unit
                                radius: height / 2
                                color: root.successBg
                                border.width: 1 * design.unit
                                border.color: root.successEdge
                                Rectangle {
                                    id: autoSaveDot
                                    x: 11 * design.unit
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 7 * design.unit
                                    height: 7 * design.unit
                                    radius: 3.5 * design.unit
                                    color: root.successDot
                                }
                                Line {
                                    id: autoSaveWords
                                    objectName: "heroAutoSaveWords"
                                    unit: design.unit
                                    x: autoSaveDot.x + autoSaveDot.width + 7 * design.unit
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: Math.max(20 * design.unit, parent.width - x - 11 * design.unit)
                                    text: root.resuming ? (Device.clock.length >= 0 ? Words.stateReadyPill(true, Session.pausedSince) : "") : (root.currentTile && root.currentTile.stateWords.length > 0 ? root.currentTile.stateWords : Words.homeSaveStateReady)
                                    color: root.successInk
                                    elide: Text.ElideRight
                                    size: 13
                                    weight: Font.DemiBold
                                }
                            }
                        }
                        Line {
                            id: heroBlurb
                            objectName: "heroBlurb"
                            unit: design.unit
                            x: 96 * design.unit
                            y: heroMetaRow.y + heroMetaRow.height + 12 * design.unit
                            width: Math.min(680 * design.unit, titleLine.width)
                            visible: root.heroDescription.length > 0
                            text: root.heroDescription
                            color: ink.overSceneSub
                            wrapMode: Text.WordWrap
                            maximumLineCount: 2
                            elide: Text.ElideRight
                            lineHeightMode: Text.FixedHeight
                            lineHeight: 1.42 * 17
                            size: 17
                            weight: Font.Normal
                        }
                        // Hero 4-button action bar: A Resume/Play, Y Launch Fresh, X Game Details, and circular rose Favorite toggle.
                        Row {
                            id: actionButtons
                            objectName: "buttons"
                            x: 96 * design.unit
                            y: (heroBlurb.visible ? heroBlurb.y + heroBlurb.height : heroMetaRow.y + heroMetaRow.height) + 18 * design.unit
                            spacing: 12 * design.unit
                            visible: root.currentTile !== null
                            Pill {
                                id: playButton
                                objectName: "button.0"
                                place: 0
                                unit: design.unit
                                controller: frame.controller
                                pixelScale: canvas.unit
                                filled: true
                                leadGlyph: true
                                button: PadGlyph.Accept
                                label: root.heroHasResume ? Words.homeResumeGame : Words.homePlayGame
                                tall: 54
                                glyphSide: 32
                                leadLetterSize: 16
                                labelSize: 18
                                labelWeight: Font.DemiBold
                                lead: 13
                                trail: 24
                                gap: 10
                                onActivated: Actions.play(root.currentTile?.key ?? "")
                                KeyNavigation.right: freshButton
                                KeyNavigation.up: status.search
                                KeyNavigation.down: root.currentTile
                            }
                            Pill {
                                id: freshButton
                                objectName: "button.1"
                                place: 1
                                unit: design.unit
                                controller: frame.controller
                                pixelScale: canvas.unit
                                filled: false
                                fill: root.secondaryPillFill
                                outline: root.secondaryPillOutline
                                borderWidth: 1.5 * design.unit
                                button: PadGlyph.Search
                                label: Words.homeLaunchFresh
                                tall: 54
                                glyphSide: 30
                                letterSize: 15
                                labelSize: 18
                                labelWeight: Font.Medium
                                lead: 13
                                trail: 22
                                gap: 10
                                onActivated: Actions.playFresh(root.currentTile?.key ?? "")
                                KeyNavigation.left: playButton
                                KeyNavigation.right: detailsButton
                                KeyNavigation.up: status.search
                                KeyNavigation.down: root.currentTile
                            }
                            Pill {
                                id: detailsButton
                                objectName: "button.2"
                                place: 2
                                unit: design.unit
                                controller: frame.controller
                                pixelScale: canvas.unit
                                filled: false
                                fill: root.secondaryPillFill
                                outline: root.secondaryPillOutline
                                borderWidth: 1.5 * design.unit
                                button: PadGlyph.Screensaver
                                label: Words.homeGameDetails
                                tall: 54
                                glyphSide: 30
                                letterSize: 15
                                labelSize: 18
                                labelWeight: Font.Medium
                                lead: 13
                                trail: 22
                                gap: 10
                                onActivated: Actions.openPage(root.currentTile?.key ?? "")
                                KeyNavigation.left: freshButton
                                KeyNavigation.right: favButton
                                KeyNavigation.up: status.search
                                KeyNavigation.down: root.currentTile
                            }
                            Walkable {
                                id: favButton
                                objectName: "heroFavButton"
                                controller: frame.controller
                                width: 54 * design.unit
                                height: 54 * design.unit
                                Accessible.name: root.heroFavourite ? Words.desktopUnfavouriteLabel : Words.desktopFavouriteLabel
                                onActivated: Actions.favourite(root.currentTile?.key ?? "")
                                KeyNavigation.left: detailsButton
                                KeyNavigation.right: allGamesChip.visible ? allGamesChip : null
                                KeyNavigation.up: status.search
                                KeyNavigation.down: root.currentTile
                                Rectangle {
                                    anchors.fill: parent
                                    radius: height / 2
                                    color: root.heroFavourite ? root.roseBg : root.roseRestBg
                                    border.width: root.heroFavourite ? 0 : 1.5 * design.unit
                                    border.color: root.roseBorder
                                }
                                Shape {
                                    anchors.centerIn: parent
                                    width: 22 * design.unit
                                    height: 20 * design.unit
                                    preferredRendererType: Shape.CurveRenderer
                                    ShapePath {
                                        strokeWidth: root.heroFavourite ? 0 : 2 * design.unit
                                        strokeColor: ink.rose
                                        fillColor: root.heroFavourite ? (ink.isLight ? "#FFF7F0" : "#07080F") : "transparent"
                                        PathMove { x: 11 * design.unit; y: 18 * design.unit }
                                        PathCubic {
                                            x: 2 * design.unit; y: 7.5 * design.unit
                                            control1X: 4.5 * design.unit; control1Y: 13.5 * design.unit
                                            control2X: 2 * design.unit; control2Y: 10.5 * design.unit
                                        }
                                        PathCubic {
                                            x: 11 * design.unit; y: 6 * design.unit
                                            control1X: 2 * design.unit; control1Y: 3.2 * design.unit
                                            control2X: 8.2 * design.unit; control2Y: 2.2 * design.unit
                                        }
                                        PathCubic {
                                            x: 20 * design.unit; y: 7.5 * design.unit
                                            control1X: 13.8 * design.unit; control1Y: 2.2 * design.unit
                                            control2X: 20 * design.unit; control2Y: 3.2 * design.unit
                                        }
                                        PathCubic {
                                            x: 11 * design.unit; y: 18 * design.unit
                                            control1X: 20 * design.unit; control1Y: 10.5 * design.unit
                                            control2X: 17.5 * design.unit; control2Y: 13.5 * design.unit
                                        }
                                    }
                                }
                                FocusRing {
                                    anchors.fill: parent
                                    radius: height / 2
                                    pixelScale: canvas.unit
                                    visible: favButton.activeFocus
                                }
                            }
                        }
                        // Right-hand Hero Media Stage: 640x360 video/still frame with overlapping 192x246 3D box art.
                        Item {
                            id: heroMedia
                            objectName: "heroMedia"
                            x: parent.width - 96 * design.unit - width
                            y: 136 * design.unit
                            width: 780 * design.unit
                            height: 364 * design.unit
                            visible: root.currentTile !== null && (root.heroPicture.length > 0 || (root.resuming && Session.frame !== null) || (Library.previewShowing && Library.previewFrame !== null)) && encore.handed > 0.1
                            opacity: encore.mainOpacity
                            ShaderEffectSource {
                                id: pausedTexture
                                readonly property Item frame: Session.frame
                                sourceItem: root.resuming && heroMedia.visible ? pausedTexture.frame : null
                                hideSource: false
                                visible: false
                                textureSize: Qt.size(Math.max(1, Math.ceil(heroPreviewFrame.width * canvas.unit)), Math.max(1, Math.ceil(heroPreviewFrame.height * canvas.unit)))
                            }
                            ShaderEffectSource {
                                id: previewTexture
                                readonly property Item frame: Library.previewFrame
                                sourceItem: !root.resuming && Library.previewShowing && heroMedia.visible ? previewTexture.frame : null
                                live: true
                                hideSource: false
                                visible: false
                                textureSize: Qt.size(Math.max(1, Math.ceil(heroPreviewFrame.width * canvas.unit)), Math.max(1, Math.ceil(heroPreviewFrame.height * canvas.unit)))
                            }
                            Rectangle {
                                id: heroPreviewFrame
                                objectName: "heroPreviewFrame"
                                x: parent.width - width
                                y: 0
                                width: 640 * design.unit
                                height: 360 * design.unit
                                radius: 18 * design.unit
                                color: "#05060B"
                                border.width: 1.5 * design.unit
                                border.color: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 0.28)
                                TapHandler {
                                    onTapped: (point) => {
                                        if (point.position.x < previewMuteBadge.x || point.position.x > previewMuteBadge.x + previewMuteBadge.width || point.position.y < previewMuteBadge.y || point.position.y > previewMuteBadge.y + previewMuteBadge.height)
                                            Actions.openPage(root.currentTile?.key ?? "")
                                    }
                                }
                                RoundPicture {
                                    objectName: "heroPreviewPicture"
                                    readonly property bool backdrop: true
                                    anchors.fill: parent
                                    visible: !(root.resuming && Session.frame !== null) && !(Library.previewShowing && Library.previewFrame !== null)
                                    source: heroMedia.visible ? root.heroPicture : ""
                                    radius: 18 * design.unit
                                    crop: true
                                    pixelScale: canvas.unit
                                }
                                Shape {
                                    id: livePreviewStage
                                    objectName: "heroVideoPicture"
                                    readonly property bool backdrop: true
                                    anchors.fill: parent
                                    visible: !root.resuming && Library.previewShowing && Library.previewFrame !== null
                                    preferredRendererType: Shape.CurveRenderer
                                    ShapePath {
                                        strokeColor: "transparent"
                                        fillColor: "transparent"
                                        fillItem: previewTexture
                                        fillTransform: PlanarTransform.fromScale(livePreviewStage.width / Math.max(1, previewTexture.textureSize.width), livePreviewStage.height / Math.max(1, previewTexture.textureSize.height))
                                        PathRectangle {
                                            width: livePreviewStage.width
                                            height: livePreviewStage.height
                                            radius: 18 * design.unit
                                        }
                                    }
                                }
                                Shape {
                                    id: liveSessionStage
                                    objectName: "heroSessionPicture"
                                    readonly property bool backdrop: true
                                    anchors.fill: parent
                                    visible: root.resuming && Session.frame !== null
                                    preferredRendererType: Shape.CurveRenderer
                                    ShapePath {
                                        strokeColor: "transparent"
                                        fillColor: "transparent"
                                        fillItem: pausedTexture
                                        fillTransform: PlanarTransform.fromScale(liveSessionStage.width / Math.max(1, pausedTexture.textureSize.width), liveSessionStage.height / Math.max(1, pausedTexture.textureSize.height))
                                        PathRectangle {
                                            width: liveSessionStage.width
                                            height: liveSessionStage.height
                                            radius: 18 * design.unit
                                        }
                                    }
                                }
                                Rectangle {
                                    anchors.fill: parent
                                    radius: 18 * design.unit
                                    gradient: Gradient {
                                        GradientStop { position: 0.0; color: Qt.rgba(5 / 255, 6 / 255, 11 / 255, 0.36) }
                                        GradientStop { position: 0.28; color: "transparent" }
                                        GradientStop { position: 0.66; color: "transparent" }
                                        GradientStop { position: 1.0; color: Qt.rgba(5 / 255, 6 / 255, 11 / 255, 0.84) }
                                    }
                                }
                                // Top-left preview mode badge (VIDEO PREVIEW / SCREENSHOT STILL).
                                Rectangle {
                                    objectName: "heroPreviewBadge"
                                    x: 14 * design.unit
                                    y: 12 * design.unit
                                    width: previewBadgeRow.implicitWidth + 22 * design.unit
                                    height: 26 * design.unit
                                    radius: height / 2
                                    color: "#CC05060B"
                                    border.width: 1 * design.unit
                                    border.color: Qt.rgba(1, 1, 1, 0.16)
                                    Row {
                                        id: previewBadgeRow
                                        anchors.centerIn: parent
                                        spacing: 7 * design.unit
                                        Rectangle {
                                            width: 7 * design.unit
                                            height: 7 * design.unit
                                            radius: 3.5 * design.unit
                                            anchors.verticalCenter: parent.verticalCenter
                                            color: root.previewIsVideo ? root.successDot : root.stillDot
                                        }
                                        Line {
                                            objectName: "heroPreviewBadgeWords"
                                            unit: design.unit
                                            anchors.verticalCenter: parent.verticalCenter
                                            text: root.previewIsVideo ? Words.homeVideoPreview : Words.homeScreenshotStill
                                            capitalization: Font.AllUppercase
                                            color: "#F4F1EC"
                                            size: 11.5
                                            weight: Font.DemiBold
                                            spacing: 0.06 * 11.5
                                        }
                                    }
                                }
                                // Top-right mute toggle pill (Muted (R3) / Audio On (R3)).
                                Rectangle {
                                    id: previewMuteBadge
                                    objectName: "heroPreviewMute"
                                    x: parent.width - width - 14 * design.unit
                                    y: 12 * design.unit
                                    width: previewMuteWords.implicitWidth + 22 * design.unit
                                    height: 26 * design.unit
                                    radius: height / 2
                                    color: "#CC05060B"
                                    border.width: 1 * design.unit
                                    border.color: Qt.rgba(1, 1, 1, 0.16)
                                    TapHandler {
                                        onTapped: root.previewMuted = !root.previewMuted
                                    }
                                    Line {
                                        id: previewMuteWords
                                        objectName: "heroPreviewMuteWords"
                                        unit: design.unit
                                        anchors.centerIn: parent
                                        text: root.previewMuted ? Words.homeMutedR3 : Words.homeAudioOnR3
                                        color: "#DCE0EC"
                                        size: 11.5
                                        weight: Font.Medium
                                    }
                                }
                                // Bottom progress track and clock shown while a video preview clip is playing.
                                Item {
                                    id: videoProgressRow
                                    objectName: "heroPreviewProgress"
                                    visible: !root.resuming && Library.previewShowing && Library.previewDuration > 0
                                    x: 16 * design.unit
                                    y: parent.height - 26 * design.unit
                                    width: parent.width - 32 * design.unit
                                    height: 16 * design.unit
                                    Rectangle {
                                        id: videoTrack
                                        objectName: "heroPreviewTrack"
                                        x: 0
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: Math.max(40 * design.unit, parent.width - videoClock.implicitWidth - 12 * design.unit)
                                        height: 4 * design.unit
                                        radius: 2 * design.unit
                                        color: Qt.rgba(1, 1, 1, 0.22)
                                        Rectangle {
                                            width: parent.width * Math.max(0, Math.min(1, Library.previewPosition / Math.max(1, Library.previewDuration)))
                                            height: parent.height
                                            radius: parent.radius
                                            color: "#F6E7D8"
                                        }
                                    }
                                    Line {
                                        id: videoClock
                                        objectName: "heroPreviewClock"
                                        unit: design.unit
                                        x: parent.width - implicitWidth
                                        anchors.verticalCenter: parent.verticalCenter
                                        family: Tokens.faceCode
                                        text: Words.clipProgressLine(Library.previewPosition, Library.previewDuration)
                                        color: "#F4F1EC"
                                        size: 11.5
                                        weight: Font.Medium
                                    }
                                }
                            }
                            // Overlapping 3D box art perched on lower-left corner of preview stage with alpha-aware shadow on RHI.
                            Item {
                                id: heroBoxOverlay
                                objectName: "heroBoxOverlay"
                                z: 2
                                x: 0
                                y: parent.height - height - 8 * design.unit
                                width: 192 * design.unit
                                height: 246 * design.unit
                                visible: root.heroBox3d.length > 0 || root.heroCover.length > 0
                                readonly property real shadowPad: 28 * design.unit
                                Item {
                                    id: heroBox3dPadWrap
                                    x: -heroBoxOverlay.shadowPad
                                    y: -heroBoxOverlay.shadowPad
                                    width: heroBoxOverlay.width + 2 * heroBoxOverlay.shadowPad
                                    height: heroBoxOverlay.height + 2 * heroBoxOverlay.shadowPad
                                    visible: root.heroBox3d.length > 0 && !heroBox3dShadow.active
                                    layer.enabled: root.useShaderEffects && root.heroBox3d.length > 0
                                    layer.smooth: true
                                    Image {
                                        id: heroBox3dImg
                                        objectName: "heroBoxArt3d"
                                        x: heroBoxOverlay.shadowPad
                                        y: heroBoxOverlay.shadowPad
                                        width: heroBoxOverlay.width
                                        height: heroBoxOverlay.height
                                        source: heroMedia.visible && root.heroBox3d.length > 0 ? root.heroBox3d : ""
                                        fillMode: Image.PreserveAspectFit
                                        horizontalAlignment: Image.AlignLeft
                                        verticalAlignment: Image.AlignBottom
                                        asynchronous: true
                                    }
                                }
                                Loader {
                                    id: heroBox3dShadow
                                    active: root.useShaderEffects && root.heroBox3d.length > 0 && heroBox3dImg.status === Image.Ready
                                    x: heroBox3dPadWrap.x
                                    y: heroBox3dPadWrap.y
                                    width: heroBox3dPadWrap.width
                                    height: heroBox3dPadWrap.height
                                    sourceComponent: MultiEffect {
                                        anchors.fill: parent
                                        source: heroBox3dPadWrap
                                        autoPaddingEnabled: false
                                        shadowEnabled: true
                                        shadowColor: Qt.rgba(0, 0, 0, 0.72)
                                        shadowBlur: 0.48
                                        shadowVerticalOffset: 10 * design.unit
                                    }
                                }
                                Glow {
                                    objectName: "heroBoxGlow"
                                    x: heroCoverImg.paintedX
                                    y: heroCoverImg.paintedY
                                    width: heroCoverImg.paintedWidth
                                    height: heroCoverImg.paintedHeight
                                    visible: heroCoverImg.visible && heroCoverImg.paintedWidth > 0 && heroCoverImg.paintedHeight > 0
                                    radius: 12 * design.unit
                                    color: Qt.rgba(0, 0, 0, 0.72)
                                    blur: 28 * design.unit
                                    offsetY: 12 * design.unit
                                    pixelScale: canvas.unit
                                }
                                RoundPicture {
                                    id: heroCoverImg
                                    objectName: "heroBoxArt"
                                    anchors.fill: parent
                                    visible: root.heroBox3d.length === 0 && root.heroCover.length > 0
                                    source: heroMedia.visible && root.heroBox3d.length === 0 ? root.heroCover : ""
                                    radius: 12 * design.unit
                                    crop: false
                                    pixelScale: canvas.unit
                                }
                            }
                        }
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
                            KeyNavigation.left: favButton.visible ? favButton : status.search
                            KeyNavigation.up: root.firstButton ?? status.search
                            KeyNavigation.down: root.currentTile ?? (openCollectionsLink.visible ? openCollectionsLink : root.firstQuickItem)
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
                                    KeyNavigation.up: root.firstButton ?? status.search
                                    KeyNavigation.down: root.firstQuickItem ?? (browseAllConsoles.visible ? browseAllConsoles : (openCollectionsLink.visible ? openCollectionsLink : (allGamesChip.visible ? allGamesChip : null)))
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
                        Item {
                            id: belowFold
                            objectName: "homeBelowFold"
                            x: 96 * design.unit
                            y: row.y + row.height + 24 * design.unit
                            width: parent.width - 192 * design.unit
                            height: 132 * design.unit
                            visible: (Library.consoles.count > 0 || Library.favourites.count > 0) && encore.handed > 0.1
                            opacity: encore.footerOpacity
                            Rectangle {
                                id: jumpPanel
                                objectName: "homeJumpPanel"
                                x: 0
                                y: 0
                                width: Math.round(parent.width * 0.55)
                                height: parent.height
                                radius: 17 * design.unit
                                color: root.panelFill
                                border.width: 1 * design.unit
                                border.color: root.panelBorder
                                Line {
                                    id: jumpHeading
                                    objectName: "homeJumpHeading"
                                    unit: design.unit
                                    x: 18 * design.unit
                                    y: 14 * design.unit
                                    text: Words.jumpToSystem
                                    color: Tokens.textStrong
                                    size: 15
                                    weight: Font.DemiBold
                                }
                                Walkable {
                                    id: browseAllConsoles
                                    objectName: "homeBrowseConsoles"
                                    controller: frame.controller
                                    visible: Library.consoles.count > 0
                                    x: parent.width - 18 * design.unit - width
                                    y: 12 * design.unit
                                    width: browseAllConsolesWords.implicitWidth + 16 * design.unit
                                    height: 26 * design.unit
                                    Accessible.name: Words.browseAllConsoles(Library.consoles.count)
                                    onActivated: Actions.openSection(nav.keys.length > 1 ? nav.keys[1] : "")
                                    KeyNavigation.up: root.currentTile ?? (allGamesChip.visible ? allGamesChip : status.search)
                                    KeyNavigation.down: root.firstQuickConsole ?? (allSystemsChip.visible ? allSystemsChip : null)
                                    KeyNavigation.right: openCollectionsLink.visible ? openCollectionsLink : (allGamesChip.visible ? allGamesChip : null)
                                    Line {
                                        id: browseAllConsolesWords
                                        objectName: "homeBrowseConsolesWords"
                                        unit: design.unit
                                        anchors.centerIn: parent
                                        text: Words.browseAllConsoles(Library.consoles.count)
                                        color: Tokens.muted
                                        size: 12.5
                                        weight: Font.Medium
                                    }
                                    FocusRing {
                                        anchors.fill: parent
                                        radius: 8 * design.unit
                                        pixelScale: canvas.unit
                                        visible: browseAllConsoles.activeFocus
                                    }
                                }
                                Row {
                                    id: systemChipsRow
                                    objectName: "homeSystemChips"
                                    x: 18 * design.unit
                                    y: 50 * design.unit
                                    spacing: 10 * design.unit
                                    Repeater {
                                        id: quickConsoles
                                        model: Library.consoles
                                        onItemAdded: (index, item) => root.firstQuickConsole = index === 0 ? item : root.firstQuickConsole
                                        Walkable {
                                            id: quickConsole
                                            required property int index
                                            required property string key
                                            required property string name
                                            required property int count
                                            required property real hue
                                            readonly property real u: design ? design.unit : 1
                                            readonly property real ps: canvas ? canvas.unit : 1
                                            controller: frame.controller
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
                                                color: root.chipFill
                                                border.width: quickConsole.activeFocus ? 0 : 1 * quickConsole.u
                                                border.color: root.chipBorder
                                            }
                                            PlanetSphere {
                                                id: quickSphere
                                                unit: quickConsole.u
                                                planet: quickConsole.index
                                                side: 22
                                                pixelScale: canvas ? canvas.unit : 1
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
                                        controller: frame.controller
                                        visible: Library.consoles.count > 0
                                        width: Math.floor((jumpPanel.width - 36 * design.unit - 40 * design.unit) / 5)
                                        height: 64 * design.unit
                                        Accessible.name: Words.allSystemsChip(Library.consoles.count)
                                        onActivated: Actions.openSection(nav.keys.length > 1 ? nav.keys[1] : "")
                                        KeyNavigation.up: browseAllConsoles
                                        KeyNavigation.left: quickConsoles.count > 0 ? quickConsoles.itemAt(Math.min(4, quickConsoles.count) - 1) : null
                                        KeyNavigation.right: root.firstFavMini ?? (openCollectionsLink.visible ? openCollectionsLink : null)
                                        Rectangle {
                                            anchors.fill: parent
                                            radius: 12 * design.unit
                                            color: root.chipFill
                                            border.width: allSystemsChip.activeFocus ? 0 : 1 * design.unit
                                            border.color: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 0.34)
                                        }
                                        Rectangle {
                                            id: allSysBadge
                                            x: 11 * design.unit
                                            anchors.verticalCenter: parent.verticalCenter
                                            width: 24 * design.unit
                                            height: 24 * design.unit
                                            radius: 12 * design.unit
                                            color: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 0.16)
                                            Line {
                                                unit: design.unit
                                                anchors.centerIn: parent
                                                text: Words.count(Library.consoles.count)
                                                color: Tokens.accent
                                                size: 12
                                                weight: Font.Bold
                                            }
                                        }
                                        Column {
                                            x: allSysBadge.x + allSysBadge.width + 9 * design.unit
                                            anchors.verticalCenter: parent.verticalCenter
                                            width: Math.max(20 * design.unit, parent.width - x - 10 * design.unit)
                                            spacing: 2 * design.unit
                                            Line {
                                                objectName: "homeAllSystemsTitle"
                                                unit: design.unit
                                                width: parent.width
                                                elide: Text.ElideRight
                                                text: Words.allSystemsChip(Library.consoles.count)
                                                color: Tokens.textStrong
                                                size: 13.5
                                                weight: Font.DemiBold
                                            }
                                            Line {
                                                objectName: "homeAllSystemsSub"
                                                unit: design.unit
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
                                            radius: 12 * design.unit
                                            pixelScale: canvas.unit
                                            visible: allSystemsChip.activeFocus
                                        }
                                    }
                                }
                            }
                            Rectangle {
                                id: favPanel
                                objectName: "homeFavPanel"
                                x: jumpPanel.width + 20 * design.unit
                                y: 0
                                width: parent.width - x
                                height: parent.height
                                radius: 17 * design.unit
                                color: root.panelFill
                                border.width: 1 * design.unit
                                border.color: root.panelBorder
                                Row {
                                    id: favHeadRow
                                    x: 18 * design.unit
                                    y: 12 * design.unit
                                    spacing: 8 * design.unit
                                    Line {
                                        objectName: "homeFavHeading"
                                        unit: design.unit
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
                                            readonly property real u: design ? design.unit : 1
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
                                    controller: frame.controller
                                    x: parent.width - 18 * design.unit - width
                                    y: 12 * design.unit
                                    width: openColWords.implicitWidth + 16 * design.unit
                                    height: 26 * design.unit
                                    Accessible.name: Words.homeOpenCollections
                                    onActivated: Actions.openSection(nav.keys.length > 2 ? nav.keys[2] : "")
                                    KeyNavigation.left: browseAllConsoles.visible ? browseAllConsoles : null
                                    KeyNavigation.up: allGamesChip.visible ? allGamesChip : (root.currentTile ?? status.search)
                                    KeyNavigation.down: root.firstFavMini ?? (allSystemsChip.visible ? allSystemsChip : null)
                                    Line {
                                        id: openColWords
                                        objectName: "homeOpenCollectionsWords"
                                        unit: design.unit
                                        anchors.centerIn: parent
                                        text: Words.homeOpenCollections
                                        color: Tokens.muted
                                        size: 12.5
                                        weight: Font.Medium
                                    }
                                    FocusRing {
                                        anchors.fill: parent
                                        radius: 8 * design.unit
                                        pixelScale: canvas.unit
                                        visible: openCollectionsLink.activeFocus
                                    }
                                }
                                Row {
                                    id: favMiniRow
                                    objectName: "homeFavMiniRow"
                                    x: 18 * design.unit
                                    y: 50 * design.unit
                                    spacing: 10 * design.unit
                                    Repeater {
                                        id: favMinis
                                        model: Library.favourites
                                        onItemAdded: (index, item) => root.firstFavMini = index === 0 ? item : root.firstFavMini
                                        Walkable {
                                            id: favCard
                                            required property int index
                                            required property string key
                                            required property string title
                                            required property string cover
                                            required property string hero
                                            required property string consoleName
                                            readonly property real u: design ? design.unit : 1
                                            readonly property real ps: canvas ? canvas.unit : 1
                                            controller: frame.controller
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
                                                color: root.chipFill
                                                border.width: favCard.activeFocus ? 0 : 1 * favCard.u
                                                border.color: root.chipBorder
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
                                Row {
                                    objectName: "help-ResumePlay"
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 8 * design.unit
                                    TapHandler {
                                        onTapped: Actions.play(root.currentTile?.key ?? "")
                                    }
                                    Glyph {
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: design.unit
                                        button: PadGlyph.Accept
                                        family: Device.family
                                        lead: true
                                        side: 26
                                        leadLetterSize: 13.5
                                        leadWeight: Font.Bold
                                        leadFill: Tokens.accent
                                        leadInk: Tokens.overAccent
                                    }
                                    Line {
                                        objectName: "helpWords-ResumePlay"
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: design.unit
                                        text: Words.homeResumeOrPlay
                                        color: Tokens.textStrong
                                        size: 15
                                        weight: Font.Normal
                                    }
                                }
                                Row {
                                    objectName: "help-LaunchFresh"
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 8 * design.unit
                                    TapHandler {
                                        onTapped: Actions.playFresh(root.currentTile?.key ?? "")
                                    }
                                    Glyph {
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: design.unit
                                        button: PadGlyph.Search
                                        family: Device.family
                                        leads: false
                                        side: 24
                                        letterSize: 13
                                        ring: Tokens.muted
                                        ink: Tokens.text
                                    }
                                    Line {
                                        objectName: "helpWords-LaunchFresh"
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: design.unit
                                        text: Words.homeLaunchFresh
                                        color: Tokens.text
                                        size: 15
                                        weight: Font.Normal
                                    }
                                }
                                Row {
                                    objectName: "help-GameDetails"
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 8 * design.unit
                                    TapHandler {
                                        onTapped: Actions.openPage(root.currentTile?.key ?? "")
                                    }
                                    Glyph {
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: design.unit
                                        button: PadGlyph.Screensaver
                                        family: Device.family
                                        leads: false
                                        side: 24
                                        letterSize: 13
                                        ring: Tokens.muted
                                        ink: Tokens.text
                                    }
                                    Line {
                                        objectName: "helpWords-GameDetails"
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: design.unit
                                        text: Words.homeGameDetails
                                        color: Tokens.text
                                        size: 15
                                        weight: Font.Normal
                                    }
                                }
                                Row {
                                    objectName: "help-SwitchTab"
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 7 * design.unit
                                    TapHandler {
                                        onTapped: Actions.stepSection(1)
                                    }
                                    Glyph {
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: design.unit
                                        button: PadGlyph.PageUp
                                        family: Device.family
                                        leads: false
                                        boxSide: 24
                                        boxRadius: 6
                                        boxPadding: 7
                                        wordSize: 12
                                        ring: Tokens.muted
                                        ink: Tokens.text
                                    }
                                    Glyph {
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: design.unit
                                        button: PadGlyph.PageDown
                                        family: Device.family
                                        leads: false
                                        boxSide: 24
                                        boxRadius: 6
                                        boxPadding: 7
                                        wordSize: 12
                                        ring: Tokens.muted
                                        ink: Tokens.text
                                    }
                                    Line {
                                        objectName: "helpWords-SwitchTab"
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: design.unit
                                        text: Words.homeSwitchTab
                                        color: Tokens.text
                                        size: 15
                                        weight: Font.Normal
                                    }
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
