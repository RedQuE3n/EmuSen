pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Theme
import "../parts"

// Eclipse 2.0 Home: landscape moon handover, hero media stage, vertical 2D cover shelf, and below-fold Jump to System + Pinned & Favorites panels.
ThemeScreen {
    id: screen
    objectName: "homeScreen"
    role: ThemeScreen.Home
    splashPlace: splashPlace
    focusItems: [
        root.firstTile ?? status.search
    ]
    NormalizedCanvas {
        id: canvas
        objectName: "homeCanvas"
        FocusScope {
            id: root
            objectName: "home"
            anchors.fill: parent
            focus: true
            readonly property int gameButtons: 3
            property int current: 0
            property bool previewMuted: true
            property Item firstTile: null
            readonly property Item firstButton: buttons.count > 0 ? buttons.itemAt(0) : null
            property Item firstQuickConsole: null
            property Item firstFavMini: null
            readonly property Item firstQuickItem: firstQuickConsole && firstQuickConsole.visible ? firstQuickConsole : (firstFavMini && firstFavMini.visible ? firstFavMini : null)
            readonly property Item currentTile: tiles.count > 0 ? tiles.itemAt(Math.min(root.current, tiles.count - 1)) : null
            readonly property bool resuming: Session.hasGame && root.currentTile !== null && root.currentTile.key === Session.key
            readonly property int helpKind: root.resuming ? Help.Continue : Help.Game
            readonly property int heroStatesCount: root.currentTile ? root.currentTile.statesCount : 0
            readonly property int heroDiscCount: root.currentTile ? root.currentTile.discCount : 1
            readonly property bool heroPatched: root.currentTile ? root.currentTile.patched : false
            readonly property bool heroFavourite: root.currentTile ? root.currentTile.favourite : false
            readonly property string heroDescription: root.currentTile ? root.currentTile.description : ""
            readonly property string heroBox3d: root.currentTile ? root.currentTile.box3d : ""
            readonly property string heroCover: root.currentTile ? root.currentTile.cover : ""
            readonly property string heroPicture: root.currentTile ? (root.currentTile.hero.length > 0 ? root.currentTile.hero : (root.currentTile.miximage.length > 0 ? root.currentTile.miximage : root.currentTile.cover)) : ""
            readonly property color accentHairline: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 148 / 255)
            readonly property color glassStroke: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 56 / 255)
            readonly property color successInk: "#45C49E"
            readonly property color successBg: Qt.rgba(69 / 255, 196 / 255, 158 / 255, 0.16)
            readonly property color successEdge: Qt.rgba(69 / 255, 196 / 255, 158 / 255, 0.45)
            readonly property color roseBg: Qt.rgba(243 / 255, 201 / 255, 210 / 255, 0.92)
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
            readonly property color heroAccent: root.hues.length > 0 ? Qt.hsla((((root.hues[0] % 360) + 360) % 360) / 360, Tokens.coronaColor.hslSaturation, Tokens.coronaColor.hslLightness, 1) : Tokens.coronaColor
            // Shared night/dawn/dusk forest-mountain-moon landscape backdrop with smooth moon handover.
            EclipseLandscape {
                id: backdrop
                objectName: "backdrop"
                anchors.fill: parent
                unit: design.unit
                pixelScale: canvas.unit
                tone: Tokens.tone
                accentColor: root.heroAccent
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
                    // Hero stage: left metadata + marquee + CTAs + circular fav, right overlapping 3D box + video/still stage.
                    Item {
                        objectName: "arrivalMain"
                        anchors.fill: parent
                        opacity: encore.mainOpacity
                        transform: Translate { x: encore.mainX * design.unit }
                        Rectangle {
                            id: eyebrowPill
                            objectName: "eyebrowPill"
                            x: 96 * design.unit
                            y: 160 * design.unit
                            visible: eyebrow.text.length > 0
                            width: Math.min(heroMedia.visible ? heroMedia.x - 120 * design.unit : 820 * design.unit, eyebrowDot.width + eyebrow.implicitWidth + 38 * design.unit)
                            height: 34 * design.unit
                            radius: height / 2
                            color: ink.glass
                            border.width: 1 * design.unit
                            border.color: root.glassStroke
                            Rectangle {
                                id: eyebrowDot
                                x: 14 * design.unit
                                anchors.verticalCenter: parent.verticalCenter
                                width: 8 * design.unit
                                height: 8 * design.unit
                                radius: 4 * design.unit
                                color: root.successInk
                            }
                            Line {
                                id: eyebrow
                                objectName: "eyebrow"
                                unit: design.unit
                                x: eyebrowDot.x + eyebrowDot.width + 10 * design.unit
                                anchors.verticalCenter: parent.verticalCenter
                                width: Math.max(40 * design.unit, parent.width - x - 14 * design.unit)
                                text: root.resuming ? Words.continueLine(Session.console) : (root.currentTile ? Words.line([Words.continuePlaying, root.currentTile.consoleName]) : "")
                                capitalization: Font.AllUppercase
                                color: ink.overSceneRose
                                elide: Text.ElideRight
                                size: 15
                                weight: Font.DemiBold
                                spacing: 0.14 * 15
                            }
                        }
                        // Clear Logo marquee typographic lockup.
                        Item {
                            id: titleLine
                            objectName: "titleLine"
                            x: 96 * design.unit
                            y: eyebrowPill.y + eyebrowPill.height + 18 * design.unit
                            width: heroMedia.visible ? Math.max(420 * design.unit, heroMedia.x - 130 * design.unit) : 980 * design.unit
                            height: title.lineCount * title.lineHeight * design.unit
                        }
                        Line {
                            id: title
                            objectName: "title"
                            unit: design.unit
                            x: 96 * design.unit
                            y: titleLine.y + (titleLine.height - height) / 2
                            width: titleLine.width
                            text: root.resuming ? Session.title : root.currentTile?.title ?? (Library.consoles.count === 0 ? Words.addFolder : Words.noRecent)
                            color: ink.overScene
                            wrapMode: root.currentTile === null ? Text.WordWrap : Text.NoWrap
                            maximumLineCount: 2
                            elide: Text.ElideRight
                            lineHeightMode: Text.FixedHeight
                            lineHeight: 1.04 * 78
                            size: 78
                            weight: Tokens.weightTitle
                            spacing: -0.02 * 78
                        }
                        // Hero meta row with inline green Auto-Save Ready pill.
                        Flow {
                            id: heroMetaRow
                            objectName: "heroMetaRow"
                            x: 96 * design.unit
                            y: titleLine.y + titleLine.height + 16 * design.unit
                            width: titleLine.width
                            spacing: 14 * design.unit
                            Line {
                                id: facts
                                objectName: "facts"
                                unit: design.unit
                                width: Math.min(implicitWidth, heroMetaRow.width)
                                text: root.resuming ? (Device.clock.length >= 0 ? Words.playedFacts(Session.pausedSince, Session.played) : "") : root.currentTile?.facts ?? ""
                                color: ink.overSceneSub
                                elide: Text.ElideRight
                                size: 22
                                weight: Tokens.weightSentence
                            }
                            Rectangle {
                                id: heroAutoSaveBadge
                                objectName: "heroAutoSaveBadge"
                                visible: root.currentTile !== null && (root.resuming || root.heroStatesCount > 0)
                                width: autoSaveDot.width + autoSaveWords.implicitWidth + 32 * design.unit
                                height: 30 * design.unit
                                radius: height / 2
                                color: root.successBg
                                border.width: 1 * design.unit
                                border.color: root.successEdge
                                Rectangle {
                                    id: autoSaveDot
                                    x: 12 * design.unit
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 7 * design.unit
                                    height: 7 * design.unit
                                    radius: 3.5 * design.unit
                                    color: root.successInk
                                }
                                Line {
                                    id: autoSaveWords
                                    objectName: "heroAutoSaveWords"
                                    unit: design.unit
                                    x: autoSaveDot.x + autoSaveDot.width + 8 * design.unit
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: root.resuming ? Words.resumePoint(Session.pausedSince) : Words.line([Words.desktopResumeAutoLabel, Words.count(root.heroStatesCount), Words.desktopStripStates])
                                    color: root.successInk
                                    size: 14
                                    weight: Font.DemiBold
                                }
                            }
                        }
                        Line {
                            id: heroBlurb
                            objectName: "heroBlurb"
                            unit: design.unit
                            x: 96 * design.unit
                            y: heroMetaRow.y + heroMetaRow.height + 14 * design.unit
                            width: Math.min(Math.round(root.width * 0.375), titleLine.width)
                            visible: root.heroDescription.length > 0
                            text: root.heroDescription
                            color: ink.overSceneSub
                            wrapMode: Text.WordWrap
                            maximumLineCount: 2
                            elide: Text.ElideRight
                            lineHeightMode: Text.FixedHeight
                            lineHeight: 1.4 * 19
                            size: 19
                            weight: Font.Normal
                        }
                        // Primary actions + Launch Fresh + circular heart Favorite button.
                        Row {
                            id: actionButtons
                            objectName: "buttons"
                            x: 96 * design.unit
                            y: (heroBlurb.visible ? heroBlurb.y + heroBlurb.height : heroMetaRow.y + heroMetaRow.height) + 22 * design.unit
                            spacing: 14 * design.unit
                            visible: root.currentTile !== null
                            Repeater {
                                id: buttons
                                model: Help.entries(root.helpKind, { card: true })
                                Pill {
                                    id: pill
                                    required property int index
                                    required property var model
                                    unit: design.unit
                                    controller: frame.controller
                                    objectName: "button." + pill.index
                                    place: pill.index
                                    pixelScale: canvas.unit
                                    visible: pill.index < 2
                                    live: pill.model.enabled ?? true
                                    filled: pill.index === 0
                                    fill: Tokens.surfaceRaised
                                    tall: 62
                                    borderWidth: pill.index === 0 ? 1.5 * design.unit : Tokens.hoverBorder
                                    outline: pill.index === 0 ? root.accentHairline : ink.pillLine
                                    leadGlyph: pill.index === 0
                                    labelWeight: pill.index === 0 ? Font.DemiBold : Font.Normal
                                    glyphSide: pill.index === 0 ? 38 : 36
                                    leadLetterSize: 18
                                    labelSize: 21
                                    trail: 26
                                    gap: 12
                                    onActivated: pill.index === 0 ? Actions.play(root.currentTile?.key ?? "") : frame.controller.offer(pill.button)
                                    KeyNavigation.left: pill.index > 0 ? buttons.itemAt(pill.index - 1) : null
                                    KeyNavigation.right: pill.index === 0 ? buttons.itemAt(1) : (freshButton.visible ? freshButton : favButton)
                                    KeyNavigation.up: status.search
                                    KeyNavigation.down: root.currentTile
                                }
                            }
                            Pill {
                                id: freshButton
                                objectName: "button.3"
                                place: 3
                                unit: design.unit
                                controller: frame.controller
                                pixelScale: canvas.unit
                                visible: root.currentTile !== null && (root.resuming || root.heroStatesCount > 0)
                                button: PadGlyph.Random
                                label: Words.bigPicturePlayFresh
                                fill: Tokens.surfaceRaised
                                tall: 62
                                glyphSide: 36
                                labelSize: 21
                                trail: 24
                                gap: 12
                                borderWidth: Tokens.hoverBorder
                                outline: ink.pillLine
                                onActivated: Actions.playFresh(root.currentTile?.key ?? "")
                                KeyNavigation.left: buttons.count > 1 ? buttons.itemAt(1) : buttons.itemAt(0)
                                KeyNavigation.right: favButton
                                KeyNavigation.up: status.search
                                KeyNavigation.down: root.currentTile
                            }
                            // Circular Favorite heart toggle button matching Pilot .fav-btn.
                            Walkable {
                                id: favButton
                                objectName: "heroFavButton"
                                controller: frame.controller
                                width: 62 * design.unit
                                height: 62 * design.unit
                                Accessible.name: root.heroFavourite ? Words.desktopUnfavouriteLabel : Words.desktopFavouriteLabel
                                onActivated: Actions.favourite(root.currentTile?.key ?? "")
                                KeyNavigation.left: freshButton.visible ? freshButton : (buttons.count > 1 ? buttons.itemAt(1) : buttons.itemAt(0))
                                KeyNavigation.up: status.search
                                KeyNavigation.down: root.currentTile
                                Rectangle {
                                    anchors.fill: parent
                                    radius: height / 2
                                    color: root.heroFavourite ? root.roseBg : Tokens.surfaceRaised
                                    border.width: root.heroFavourite ? 0 : 1.5 * design.unit
                                    border.color: ink.pillLine
                                }
                                Shape {
                                    anchors.centerIn: parent
                                    width: 24 * design.unit
                                    height: 22 * design.unit
                                    preferredRendererType: Shape.CurveRenderer
                                    ShapePath {
                                        strokeWidth: root.heroFavourite ? 0 : 2 * design.unit
                                        strokeColor: Tokens.text
                                        fillColor: root.heroFavourite ? Tokens.overAccent : "transparent"
                                        PathMove { x: 12 * design.unit; y: 20 * design.unit }
                                        PathCubic {
                                            x: 2 * design.unit; y: 8 * design.unit
                                            control1X: 5 * design.unit; control1Y: 15 * design.unit
                                            control2X: 2 * design.unit; control2Y: 11.5 * design.unit
                                        }
                                        PathCubic {
                                            x: 12 * design.unit; y: 6.5 * design.unit
                                            control1X: 2 * design.unit; control1Y: 3.5 * design.unit
                                            control2X: 9 * design.unit; control2Y: 2.5 * design.unit
                                        }
                                        PathCubic {
                                            x: 22 * design.unit; y: 8 * design.unit
                                            control1X: 15 * design.unit; control1Y: 2.5 * design.unit
                                            control2X: 22 * design.unit; control2Y: 3.5 * design.unit
                                        }
                                        PathCubic {
                                            x: 12 * design.unit; y: 20 * design.unit
                                            control1X: 22 * design.unit; control1Y: 11.5 * design.unit
                                            control2X: 19 * design.unit; control2Y: 15 * design.unit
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
                        // Right-hand Hero Media Stage: wide 16:9 preview frame with overlapping 3D box cover, live badge, mute pill, and progress bar.
                        Item {
                            id: heroMedia
                            objectName: "heroMedia"
                            x: parent.width - 96 * design.unit - width
                            y: 136 * design.unit
                            width: Math.round(root.width * 0.375)
                            height: 368 * design.unit
                            visible: root.currentTile !== null && (root.heroPicture.length > 0 || (root.resuming && Session.frame !== null)) && encore.handed > 0.1
                            opacity: encore.mainOpacity
                            ShaderEffectSource {
                                id: pausedTexture
                                readonly property Item frame: Session.frame
                                sourceItem: root.resuming && heroMedia.visible ? pausedTexture.frame : null
                                hideSource: false
                                visible: false
                                textureSize: Qt.size(Math.max(1, Math.ceil(heroPreviewFrame.width * canvas.unit)), Math.max(1, Math.ceil(heroPreviewFrame.height * canvas.unit)))
                            }
                            Rectangle {
                                id: heroPreviewFrame
                                objectName: "heroPreviewFrame"
                                x: 84 * design.unit
                                y: 0
                                width: parent.width - x
                                height: 356 * design.unit
                                radius: 18 * design.unit
                                color: Tokens.surface
                                border.width: 1.5 * design.unit
                                border.color: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 0.28)
                                TapHandler {
                                    onTapped: Actions.openPage(root.currentTile?.key ?? "")
                                }
                                RoundPicture {
                                    objectName: "heroPreviewPicture"
                                    readonly property bool backdrop: true
                                    anchors.fill: parent
                                    visible: !(root.resuming && Session.frame !== null)
                                    source: heroMedia.visible ? root.heroPicture : ""
                                    radius: 18 * design.unit
                                    crop: true
                                    pixelScale: canvas.unit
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
                                        GradientStop { position: 0.0; color: Qt.rgba(0, 0, 0, 0.28) }
                                        GradientStop { position: 0.55; color: "transparent" }
                                        GradientStop { position: 1.0; color: Qt.rgba(0, 0, 0, 0.78) }
                                    }
                                }
                                // Top-left preview status badge.
                                Rectangle {
                                    objectName: "heroPreviewBadge"
                                    x: 16 * design.unit
                                    y: 14 * design.unit
                                    width: previewBadgeRow.implicitWidth + 24 * design.unit
                                    height: 28 * design.unit
                                    radius: height / 2
                                    color: ink.glass
                                    border.width: 1 * design.unit
                                    border.color: root.glassStroke
                                    Row {
                                        id: previewBadgeRow
                                        anchors.centerIn: parent
                                        spacing: 7 * design.unit
                                        Rectangle {
                                            width: 7 * design.unit
                                            height: 7 * design.unit
                                            radius: 3.5 * design.unit
                                            anchors.verticalCenter: parent.verticalCenter
                                            color: root.resuming ? root.successInk : Tokens.accent
                                        }
                                        Line {
                                            unit: design.unit
                                            anchors.verticalCenter: parent.verticalCenter
                                            text: root.resuming ? Words.desktopResumeBadge : Words.desktopStripShot
                                            capitalization: Font.AllUppercase
                                            color: Tokens.textStrong
                                            size: 12
                                            weight: Font.DemiBold
                                            spacing: 0.08 * 12
                                        }
                                    }
                                }
                                // Top-right mute indicator pill.
                                Rectangle {
                                    id: previewMuteBadge
                                    objectName: "heroPreviewMute"
                                    x: parent.width - width - 16 * design.unit
                                    y: 14 * design.unit
                                    width: previewMuteWords.implicitWidth + 24 * design.unit
                                    height: 28 * design.unit
                                    radius: height / 2
                                    color: ink.glass
                                    border.width: 1 * design.unit
                                    border.color: root.glassStroke
                                    TapHandler {
                                        onTapped: root.previewMuted = !root.previewMuted
                                    }
                                    Line {
                                        id: previewMuteWords
                                        unit: design.unit
                                        anchors.centerIn: parent
                                        text: root.previewMuted ? Words.desktopIdleStatus : Words.desktopRunningStatus
                                        color: Tokens.muted
                                        size: 12
                                        weight: Font.Medium
                                    }
                                }
                                // Bottom preview progress bar.
                                Rectangle {
                                    id: videoTrack
                                    objectName: "heroPreviewTrack"
                                    x: 16 * design.unit
                                    y: parent.height - 20 * design.unit
                                    width: parent.width - 32 * design.unit
                                    height: 4 * design.unit
                                    radius: 2 * design.unit
                                    color: Qt.rgba(1, 1, 1, 0.22)
                                    Rectangle {
                                        width: parent.width * (root.resuming ? 0.62 : 0.34)
                                        height: parent.height
                                        radius: parent.radius
                                        color: Tokens.accent
                                    }
                                }
                            }
                            // Overlapping 3D box cover perched on lower-left corner of preview stage.
                            Item {
                                id: heroBoxOverlay
                                objectName: "heroBoxOverlay"
                                z: 2
                                x: 0
                                y: parent.height - height - 22 * design.unit
                                width: 158 * design.unit
                                height: 204 * design.unit
                                visible: root.heroBox3d.length > 0 || root.heroCover.length > 0
                                Glow {
                                    anchors.fill: parent
                                    radius: 12 * design.unit
                                    color: Qt.rgba(0, 0, 0, 0.65)
                                    blur: 28 * design.unit
                                    offsetY: 12 * design.unit
                                    pixelScale: canvas.unit
                                }
                                RoundPicture {
                                    objectName: "heroBoxArt"
                                    anchors.fill: parent
                                    source: heroMedia.visible ? (root.heroBox3d.length > 0 ? root.heroBox3d : root.heroCover) : ""
                                    radius: 12 * design.unit
                                    crop: root.heroBox3d.length === 0
                                    pixelScale: canvas.unit
                                }
                            }
                        }
                    }
                    // Continue Playing vertical 2D cover shelf + below-fold 2-column Jump to System / Pinned & Favorites panels.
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
                            y: 556 * design.unit
                            text: Words.continuePlaying.toLowerCase()
                            capitalization: Font.Capitalize
                            color: ink.overScene
                            size: 26
                            weight: Font.DemiBold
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
                            Accessible.name: Words.games(Library.gameCount)
                            onActivated: Actions.openSection(nav.keys.length > 1 ? nav.keys[1] : "")
                            KeyNavigation.up: root.firstButton ?? status.search
                            KeyNavigation.down: root.currentTile ?? root.firstQuickItem ?? (openCollectionsLink.visible ? openCollectionsLink : null)
                            Rectangle {
                                anchors.fill: parent
                                radius: height / 2
                                color: ink.glass
                                border.width: allGamesChip.activeFocus ? 0 : 1 * design.unit
                                border.color: root.glassStroke
                            }
                            Line {
                                id: allGamesLabel
                                objectName: "allGamesLabel"
                                unit: design.unit
                                x: 14 * design.unit
                                y: (parent.height - height) / 2
                                text: Words.line([Words.desktopAllGamesLabel, Words.count(Library.gameCount)])
                                color: Tokens.text
                                size: 14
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
                        // Vertical 2D box-cover shelf (6 cards across 1728px).
                        Item {
                            id: row
                            objectName: "recent"
                            x: 96 * design.unit
                            y: recentHeading.y + recentHeading.height + 16 * design.unit
                            width: parent.width - 192 * design.unit
                            height: 318 * design.unit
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
                                    required property bool favourite
                                    required property string lastPlayedWords
                                    required property int statesCount
                                    required property int discCount
                                    required property bool patched
                                    readonly property bool big: tile.index === root.current
                                    readonly property real radius: 16 * design.unit
                                    controller: frame.controller
                                    objectName: "tile." + tile.index
                                    focus: tile.index === 0
                                    Accessible.name: tile.title
                                    x: tile.index * (268 + 24) * design.unit
                                    y: 0
                                    width: 268 * design.unit
                                    height: row.height
                                    visible: tile.index < 6 && tile.x + tile.width <= row.width + 2 * design.unit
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
                                    KeyNavigation.down: root.firstQuickItem ?? (openCollectionsLink.visible ? openCollectionsLink : (allGamesChip.visible ? allGamesChip : null))
                                    Glow {
                                        objectName: "tileShadow." + tile.index
                                        anchors.fill: parent
                                        visible: tile.visible && !tile.activeFocus
                                        radius: tile.radius
                                        color: Qt.rgba(0, 0, 0, 0.45)
                                        blur: 26 * design.unit
                                        offsetY: 10 * design.unit
                                        pixelScale: canvas.unit
                                    }
                                    Rectangle {
                                        anchors.fill: parent
                                        radius: tile.radius
                                        color: Tokens.surface
                                        border.width: tile.activeFocus ? 0 : 1 * design.unit
                                        border.color: ink.plateEdge
                                    }
                                    // Vertical 2D box cover artwork.
                                    Item {
                                        id: tileCoverWrap
                                        x: 0
                                        y: 0
                                        width: parent.width
                                        height: 254 * design.unit
                                        RoundPicture {
                                            objectName: "tileArt." + tile.index
                                            anchors.fill: parent
                                            source: tile.visible ? (tile.cover.length > 0 ? tile.cover : tile.hero) : ""
                                            radius: tile.radius
                                            crop: true
                                            pixelScale: canvas.unit
                                        }
                                        Rectangle {
                                            objectName: "tileStateTag." + tile.index
                                            x: 10 * design.unit
                                            y: 10 * design.unit
                                            visible: tile.visible && (tile.statesCount > 0 || tile.discCount > 1)
                                            width: tileStateWords.implicitWidth + 18 * design.unit
                                            height: 24 * design.unit
                                            radius: height / 2
                                            color: ink.glass
                                            border.width: 1 * design.unit
                                            border.color: root.glassStroke
                                            Line {
                                                id: tileStateWords
                                                unit: design.unit
                                                x: 9 * design.unit
                                                y: (parent.height - height) / 2
                                                text: Words.line([tile.statesCount > 0 ? Words.line([Words.count(tile.statesCount), Words.desktopStripStates]) : "", tile.discCount > 1 ? Words.line([Words.count(tile.discCount), Words.bigPictureDiscLabel]) : ""])
                                                color: Tokens.textStrong
                                                size: 12
                                                weight: Font.DemiBold
                                            }
                                        }
                                    }
                                    // Card footer: title + console / last-played row.
                                    Line {
                                        objectName: "tileTitle." + tile.index
                                        unit: design.unit
                                        x: 14 * design.unit
                                        y: tileCoverWrap.height + 10 * design.unit
                                        width: parent.width - 28 * design.unit
                                        text: tile.title
                                        color: Tokens.textStrong
                                        elide: Text.ElideRight
                                        size: 16
                                        weight: Font.DemiBold
                                    }
                                    Line {
                                        objectName: "tileFacts." + tile.index
                                        unit: design.unit
                                        x: 14 * design.unit
                                        y: tileCoverWrap.height + 34 * design.unit
                                        width: parent.width - 28 * design.unit - tilePlayed.width - 8 * design.unit
                                        text: tile.consoleName
                                        color: Tokens.muted
                                        elide: Text.ElideRight
                                        size: 13
                                        weight: Font.Normal
                                    }
                                    Line {
                                        id: tilePlayed
                                        objectName: "tilePlayed." + tile.index
                                        unit: design.unit
                                        x: parent.width - 14 * design.unit - width
                                        y: tileCoverWrap.height + 34 * design.unit
                                        width: Math.min(implicitWidth, 96 * design.unit)
                                        text: tile.lastPlayedWords
                                        color: Tokens.muted
                                        elide: Text.ElideRight
                                        size: 12
                                        weight: Font.Normal
                                    }
                                    FocusRing {
                                        objectName: "tileRing"
                                        anchors.fill: parent
                                        radius: tile.radius
                                        gap: 4 * design.unit
                                        thickness: 3 * design.unit
                                        glowColor: ink.ringGlow
                                        glowBlur: 40 * design.unit
                                        glowSpread: 10 * design.unit
                                        bandRadius: tile.radius + 7 * design.unit
                                        pixelScale: canvas.unit
                                        visible: tile.visible && tile.activeFocus
                                        opacity: encore.handed
                                    }
                                }
                            }
                        }
                        // Below-fold 2-column panels: left Jump to System, right Pinned & Favorites.
                        Item {
                            id: belowFold
                            objectName: "homeBelowFold"
                            x: 96 * design.unit
                            y: row.y + row.height + 24 * design.unit
                            width: parent.width - 192 * design.unit
                            height: 132 * design.unit
                            visible: (Library.consoles.count > 0 || Library.favourites.count > 0) && encore.handed > 0.1
                            opacity: encore.footerOpacity
                            // Left panel: Jump to System.
                            Rectangle {
                                id: jumpPanel
                                objectName: "homeJumpPanel"
                                x: 0
                                y: 0
                                width: Math.round(parent.width * 0.52)
                                height: parent.height
                                radius: 18 * design.unit
                                color: ink.glass
                                border.width: 1 * design.unit
                                border.color: ink.plateEdge
                                Line {
                                    id: jumpHeading
                                    objectName: "homeJumpHeading"
                                    unit: design.unit
                                    x: 20 * design.unit
                                    y: 16 * design.unit
                                    text: Words.chooseAConsole
                                    color: Tokens.textStrong
                                    size: 16
                                    weight: Font.DemiBold
                                }
                                Walkable {
                                    id: browseAllConsoles
                                    objectName: "homeBrowseConsoles"
                                    controller: frame.controller
                                    x: parent.width - 20 * design.unit - width
                                    y: 14 * design.unit
                                    width: browseAllConsolesWords.implicitWidth + 16 * design.unit
                                    height: 26 * design.unit
                                    Accessible.name: Words.summary(Library.consoles.count, Library.gameCount)
                                    onActivated: Actions.openSection(nav.keys.length > 1 ? nav.keys[1] : "")
                                    KeyNavigation.up: root.currentTile ?? (allGamesChip.visible ? allGamesChip : status.search)
                                    KeyNavigation.down: root.firstQuickConsole ?? allSystemsChip
                                    KeyNavigation.right: openCollectionsLink.visible ? openCollectionsLink : (allGamesChip.visible ? allGamesChip : null)
                                    Line {
                                        id: browseAllConsolesWords
                                        unit: design.unit
                                        anchors.centerIn: parent
                                        text: Words.summary(Library.consoles.count, Library.gameCount)
                                        color: Tokens.muted
                                        size: 13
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
                                    x: 20 * design.unit
                                    y: 52 * design.unit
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
                                            controller: frame.controller
                                            objectName: "quickConsole." + quickConsole.index
                                            visible: quickConsole.index < 4
                                            width: visible ? Math.floor((jumpPanel.width - 80 * quickConsole.u) / 5) : 0
                                            height: 62 * quickConsole.u
                                            Accessible.name: quickConsole.name
                                            onActivated: Actions.openConsole(quickConsole.key)
                                            KeyNavigation.up: browseAllConsoles
                                            KeyNavigation.left: quickConsole.index > 0 ? quickConsoles.itemAt(quickConsole.index - 1) : null
                                            KeyNavigation.right: quickConsole.index + 1 < Math.min(4, quickConsoles.count) ? quickConsoles.itemAt(quickConsole.index + 1) : allSystemsChip
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 12 * quickConsole.u
                                                color: Tokens.surface
                                                border.width: quickConsole.activeFocus ? 0 : 1 * quickConsole.u
                                                border.color: ink.plateEdge
                                            }
                                            PlanetSphere {
                                                id: quickSphere
                                                unit: quickConsole.u
                                                planet: quickConsole.index
                                                side: 22
                                                pixelScale: canvas ? canvas.unit : 1
                                                x: 12 * quickConsole.u
                                                anchors.verticalCenter: parent.verticalCenter
                                            }
                                            Column {
                                                x: quickSphere.x + quickSphere.width + 10 * quickConsole.u
                                                anchors.verticalCenter: parent.verticalCenter
                                                width: Math.max(20 * quickConsole.u, quickConsole.width - x - 10 * quickConsole.u)
                                                spacing: 2 * quickConsole.u
                                                Line {
                                                    unit: quickConsole.u
                                                    width: parent.width
                                                    elide: Text.ElideRight
                                                    text: quickConsole.name
                                                    color: Tokens.textStrong
                                                    size: 14
                                                    weight: Font.DemiBold
                                                }
                                                Line {
                                                    unit: quickConsole.u
                                                    width: parent.width
                                                    elide: Text.ElideRight
                                                    text: Words.games(quickConsole.count)
                                                    color: Tokens.muted
                                                    size: 12
                                                }
                                            }
                                            FocusRing {
                                                anchors.fill: parent
                                                radius: 12 * design.unit
                                                pixelScale: canvas.unit
                                                visible: quickConsole.visible && quickConsole.activeFocus
                                            }
                                        }
                                    }
                                    Walkable {
                                        id: allSystemsChip
                                        objectName: "homeAllSystemsChip"
                                        controller: frame.controller
                                        visible: Library.consoles.count > 0
                                        width: Math.floor((jumpPanel.width - 40 * design.unit - 40 * design.unit) / 5)
                                        height: 62 * design.unit
                                        Accessible.name: Words.desktopConsolesHeading
                                        onActivated: Actions.openSection(nav.keys.length > 1 ? nav.keys[1] : "")
                                        KeyNavigation.up: browseAllConsoles
                                        KeyNavigation.left: quickConsoles.count > 0 ? quickConsoles.itemAt(Math.min(4, quickConsoles.count) - 1) : null
                                        KeyNavigation.right: root.firstFavMini ?? (openCollectionsLink.visible ? openCollectionsLink : null)
                                        Rectangle {
                                            anchors.fill: parent
                                            radius: 12 * design.unit
                                            color: Tokens.surface
                                            border.width: allSystemsChip.activeFocus ? 0 : 1 * design.unit
                                            border.color: root.accentHairline
                                        }
                                        Rectangle {
                                            id: allSysBadge
                                            x: 12 * design.unit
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
                                            x: allSysBadge.x + allSysBadge.width + 10 * design.unit
                                            anchors.verticalCenter: parent.verticalCenter
                                            width: Math.max(20 * design.unit, parent.width - x - 10 * design.unit)
                                            spacing: 2 * design.unit
                                            Line {
                                                unit: design.unit
                                                width: parent.width
                                                elide: Text.ElideRight
                                                text: Words.consoleShows[0]
                                                color: Tokens.textStrong
                                                size: 14
                                                weight: Font.DemiBold
                                            }
                                            Line {
                                                unit: design.unit
                                                width: parent.width
                                                elide: Text.ElideRight
                                                text: Words.desktopConsolesHeading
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
                            // Right panel: Pinned & Favorites.
                            Rectangle {
                                id: favPanel
                                objectName: "homeFavPanel"
                                x: jumpPanel.width + 20 * design.unit
                                y: 0
                                width: parent.width - x
                                height: parent.height
                                radius: 18 * design.unit
                                color: ink.glass
                                border.width: 1 * design.unit
                                border.color: ink.plateEdge
                                Row {
                                    id: favHeadRow
                                    x: 20 * design.unit
                                    y: 14 * design.unit
                                    spacing: 8 * design.unit
                                    Line {
                                        objectName: "homeFavHeading"
                                        unit: design.unit
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: Words.desktopFavouriteLabel
                                        color: Tokens.textStrong
                                        size: 16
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
                                            visible: pinBadge.pinned && pinBadge.index < 2
                                            width: visible ? (pinBadgeWords.implicitWidth + 18 * design.unit) : 0
                                            height: visible ? 24 * design.unit : 0
                                            radius: height / 2
                                            color: Qt.rgba(ink.rose.r, ink.rose.g, ink.rose.b, 0.16)
                                            border.width: 1 * design.unit
                                            border.color: Qt.rgba(ink.rose.r, ink.rose.g, ink.rose.b, 0.35)
                                            TapHandler {
                                                onTapped: Actions.openPlace(pinBadge.key)
                                            }
                                            Line {
                                                id: pinBadgeWords
                                                unit: design.unit
                                                anchors.centerIn: parent
                                                text: pinBadge.name
                                                color: ink.rose
                                                size: 12
                                                weight: Font.DemiBold
                                            }
                                        }
                                    }
                                }
                                Walkable {
                                    id: openCollectionsLink
                                    objectName: "homeOpenCollections"
                                    controller: frame.controller
                                    x: parent.width - 20 * design.unit - width
                                    y: 14 * design.unit
                                    width: openColWords.implicitWidth + 16 * design.unit
                                    height: 26 * design.unit
                                    Accessible.name: Words.places
                                    onActivated: Actions.openSection(nav.keys.length > 2 ? nav.keys[2] : "")
                                    KeyNavigation.left: browseAllConsoles.visible ? browseAllConsoles : null
                                    KeyNavigation.up: allGamesChip.visible ? allGamesChip : (root.currentTile ?? status.search)
                                    KeyNavigation.down: root.firstFavMini ?? (allSystemsChip.visible ? allSystemsChip : null)
                                    Line {
                                        id: openColWords
                                        unit: design.unit
                                        anchors.centerIn: parent
                                        text: nav.keys.length > 2 ? Words.line([Words.places.toLowerCase(), Words.count(Library.collections.count)]) : Words.places.toLowerCase()
                                        capitalization: Font.Capitalize
                                        color: Tokens.muted
                                        size: 13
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
                                    x: 20 * design.unit
                                    y: 52 * design.unit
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
                                            controller: frame.controller
                                            objectName: "homeFavCard." + favCard.index
                                            visible: favCard.index < 4
                                            width: visible ? Math.floor((favPanel.width - 40 * design.unit - 30 * design.unit) / 4) : 0
                                            height: 62 * design.unit
                                            Accessible.name: favCard.title
                                            onActivated: Actions.openPage(favCard.key)
                                            KeyNavigation.up: openCollectionsLink
                                            KeyNavigation.left: favCard.index > 0 ? favMinis.itemAt(favCard.index - 1) : (allSystemsChip.visible ? allSystemsChip : openCollectionsLink)
                                            KeyNavigation.right: favCard.index + 1 < Math.min(4, favMinis.count) ? favMinis.itemAt(favCard.index + 1) : null
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 12 * design.unit
                                                color: Tokens.surface
                                                border.width: favCard.activeFocus ? 0 : 1 * design.unit
                                                border.color: ink.plateEdge
                                            }
                                            RoundPicture {
                                                id: favThumb
                                                x: 8 * design.unit
                                                anchors.verticalCenter: parent.verticalCenter
                                                width: 36 * design.unit
                                                height: 48 * design.unit
                                                radius: 6 * design.unit
                                                crop: true
                                                pixelScale: canvas.unit
                                                source: favCard.visible ? (favCard.cover.length > 0 ? favCard.cover : favCard.hero) : ""
                                            }
                                            Column {
                                                x: favThumb.x + favThumb.width + 8 * design.unit
                                                anchors.verticalCenter: parent.verticalCenter
                                                width: Math.max(20 * design.unit, parent.width - x - 8 * design.unit)
                                                spacing: 2 * design.unit
                                                Line {
                                                    unit: design.unit
                                                    width: parent.width
                                                    elide: Text.ElideRight
                                                    text: favCard.title
                                                    color: Tokens.textStrong
                                                    size: 13
                                                    weight: Font.DemiBold
                                                }
                                                Line {
                                                    unit: design.unit
                                                    width: parent.width
                                                    elide: Text.ElideRight
                                                    text: favCard.consoleName
                                                    color: Tokens.muted
                                                    size: 11
                                                }
                                            }
                                            FocusRing {
                                                anchors.fill: parent
                                                radius: 12 * design.unit
                                                pixelScale: canvas.unit
                                                visible: favCard.visible && favCard.activeFocus
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    HelpLine {
                        opacity: encore.footerOpacity
                        unit: design.unit
                        controller: frame.controller
                        model: Help.entries(root.helpKind, { card: true })
                        ink: ink.overSceneHelp
                        SectionsHelp {
                            unit: design.unit
                            controller: frame.controller
                            color: ink.glass
                            borderColor: root.glassStroke
                            borderWidth: 1
                            wordsColor: ink.help
                            placeWords: tiles.count > 0 ? Words.place(root.current, tiles.count) : ""
                        }
                    }
                }
            }
        }
    }
}
