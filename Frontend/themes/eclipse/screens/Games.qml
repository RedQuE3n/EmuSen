pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Theme
import "../parts"

// Eclipse 2.0 Game Selection (Design B): left console sidebar, bottom-anchored natural-shape cover hero, right video and telemetry monolith.
ThemeScreen {
    id: screen
    objectName: "gridScreen"
    role: ThemeScreen.Games
    focusItems: [
        root.noLibrary ? onboardFolderBtn : (listCells.count > 0 ? listCells : emptyFilterBtn)
    ]
    // The preview stage the host draws its trusted clip over, in the screen's own pixels.
    readonly property string previewClipSource: root.focusedCell ? root.focusedCell.video : ""
    readonly property string previewStillSource: root.focusedArt
    readonly property bool previewMuted: root.previewMuted
    readonly property bool previewClipActive: !root.noLibrary && rightMonolith.visible && screen.previewClipSource.length > 0
    readonly property point previewStageAt: screen.width > 0 && rightMonolith.x >= 0 && rightMonolith.y >= 0 && previewVideoWrap.width > 0 && canvas.unit > 0 ? previewVideoWrap.mapToItem(screen, 0, 0) : Qt.point(0, 0)
    readonly property real previewStageX: screen.previewStageAt.x
    readonly property real previewStageY: screen.previewStageAt.y
    readonly property real previewStageW: previewVideoWrap.width * canvas.unit
    readonly property real previewStageH: previewVideoWrap.height * canvas.unit
    component Cell: Walkable {
        required property int index
        required property string key
        required property string title
        required property string cover
        required property real coverShape
        required property string hero
        required property string video
        required property string box3d
        required property string miximage
        required property string consoleId
        required property string consoleName
        required property real consoleHue
        required property int year
        required property string genre
        required property real rating
        required property bool favourite
        required property bool played
        required property string lastPlayedWords
        required property int statesCount
        required property int discCount
        required property bool patched
    }
    // A five-point star in a 24-unit box, filled or outlined.
    component Star: Item {
        id: star
        required property real unit
        property real side: 16
        property bool on: true
        property color ink: Tokens.accent
        width: star.side * star.unit
        height: width
        Shape {
            width: 24
            height: 24
            scale: star.width / 24
            transformOrigin: Item.TopLeft
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                fillColor: star.on ? star.ink : "transparent"
                strokeColor: star.ink
                strokeWidth: 1.6
                joinStyle: ShapePath.RoundJoin
                startX: 12
                startY: 2
                PathLine { x: 15.1; y: 8.3 }
                PathLine { x: 22; y: 9.3 }
                PathLine { x: 17; y: 14.1 }
                PathLine { x: 18.2; y: 21 }
                PathLine { x: 12; y: 17.8 }
                PathLine { x: 5.8; y: 21 }
                PathLine { x: 7; y: 14.1 }
                PathLine { x: 2; y: 9.3 }
                PathLine { x: 8.9; y: 8.3 }
                PathLine { x: 12; y: 2 }
            }
        }
    }
    // The favourite heart mark in a 24-unit box.
    component Heart: Item {
        id: heart
        required property real unit
        property real side: 16
        property color ink: Tokens.accent
        width: heart.side * heart.unit
        height: width
        Shape {
            width: 24
            height: 24
            scale: heart.width / 24
            transformOrigin: Item.TopLeft
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                fillColor: heart.ink
                strokeColor: "transparent"
                PathSvg { path: Marks.heart }
            }
        }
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
            readonly property int columns: 1
            readonly property real leftX: 40 * root.px
            readonly property real leftW: Math.round(Math.min(680 * root.px, root.width * 0.355))
            readonly property real workTop: 208 * root.px
            readonly property real workFoot: 1086 * root.px
            readonly property real railW: 50 * root.px
            readonly property real listX: root.leftX + root.railW + 14 * root.px
            readonly property real listW: root.leftX + root.leftW - root.listX
            readonly property real rowH: 56 * root.px
            readonly property real rowGap: 8 * root.px
            readonly property real counterH: 44 * root.px
            readonly property int rowsShown: Math.max(1, Math.floor((root.workFoot - root.counterH - root.workTop + root.rowGap) / (root.rowH + root.rowGap)))
            readonly property real rowsHeight: root.rowsShown * (root.rowH + root.rowGap) - root.rowGap
            readonly property real reach: 12 * root.px
            readonly property real stageX: root.leftX + root.leftW + 48 * root.px
            readonly property real stageRight: root.width - 64 * root.px
            readonly property real stageW: root.stageRight - root.stageX
            readonly property real asideW: Math.round(Math.min(640 * root.px, root.stageW * 0.585))
            readonly property real colGap: 32 * root.px
            readonly property real colW: root.stageW - root.asideW - root.colGap
            readonly property real asideX: root.stageX + root.colW + root.colGap
            readonly property real asideY: 196 * root.px
            readonly property real asideH: root.workFoot - root.asideY
            property bool previewMuted: true
            property int filterAt: 0
            property int letterAt: 0
            property int consoleAt: -1
            property int gameAt: -1
            readonly property var sectionPick: root.consoleAt >= 0 && root.consoleAt < consoleWatches.count ? consoleWatches.itemAt(root.consoleAt) : null
            readonly property var gamePick: root.gameAt >= 0 && root.gameAt < consoleWatches.count ? consoleWatches.itemAt(root.gameAt) : null
            readonly property var sectionWatch: root.sectionPick && root.sectionPick.here ? root.sectionPick : null
            readonly property var gameWatch: root.gamePick && root.gamePick.holds ? root.gamePick : null
            readonly property bool inConsole: root.sectionWatch !== null
            readonly property string sectionEngine: root.sectionWatch ? root.sectionWatch.engineName : ""
            readonly property bool sectionLibretro: root.sectionWatch ? root.sectionWatch.libretro : false
            readonly property string sectionGlow: root.sectionWatch ? root.sectionWatch.glow : ""
            readonly property string gameEngine: root.gameWatch ? root.gameWatch.engineName : ""
            readonly property bool gameLibretro: root.gameWatch ? root.gameWatch.libretro : false
            readonly property string gameGlow: root.gameWatch ? root.gameWatch.glow : ""
            readonly property bool isLight: Tokens.variant === Tokens.Light
            // A system's glow: its canonical core's planet, else the console's own glow, else the corona.
            readonly property color sectionSystemGlow: sectionSphere.resolvedPlanet >= 0 ? sectionSphere.tint : (root.sectionGlow.length > 0 ? root.sectionGlow : Tokens.coronaColor)
            readonly property color gameSystemGlow: coverSphere.resolvedPlanet >= 0 ? coverSphere.tint : (root.gameGlow.length > 0 ? root.gameGlow : Tokens.coronaColor)
            // Inside a console its glow; in a place of every console, the focused game's console's.
            readonly property color systemGlow: root.inConsole ? root.sectionSystemGlow : root.gameSystemGlow
            // A core chip's words: the planet's light in the dark, else the glow lifted toward white.
            readonly property color sectionCoreInk: root.isLight ? Tokens.text : (sectionSphere.resolvedPlanet >= 0 ? sectionSphere.tintLight : Qt.tint(root.sectionSystemGlow, "#99FFFFFF"))
            readonly property color gameCoreInk: root.isLight ? Tokens.text : (coverSphere.resolvedPlanet >= 0 ? coverSphere.tintLight : Qt.tint(root.gameSystemGlow, "#99FFFFFF"))
            readonly property color coronaInk: root.isLight ? Tokens.textStrong : Tokens.coronaColor
            property string settingsKey
            property string backWords
            property string pageWords
            property string letterWords
            readonly property bool noLibrary: Library.consoles.count === 0 && listCells.count === 0 && !Browse.searched
            readonly property var focusedCell: listCells.currentItem
            readonly property bool factsHere: root.focusedCell !== null && Browse.factsKey === root.focusedCell.key
            readonly property string focusedYear: root.focusedCell && root.focusedCell.year > 0 ? String(root.focusedCell.year) : (root.factsHere ? Browse.year : "")
            readonly property bool hasFanart: root.focusedCell !== null && root.focusedCell.hero.length > 0 && root.focusedCell.hero !== root.focusedCell.cover
            readonly property string focusedArt: root.focusedCell ? (root.hasFanart ? root.focusedCell.hero : (root.focusedCell.miximage.length > 0 ? root.focusedCell.miximage : root.focusedCell.cover)) : ""
            readonly property bool focusedPaused: root.focusedCell !== null && Session.hasGame && Session.key === root.focusedCell.key
            readonly property int mediaAt: root.focusedCell && root.focusedCell.video.length > 0 ? 0 : (root.hasFanart ? 1 : 2)
            readonly property color successInk: Tokens.variant === Tokens.Light ? "#1E7A5F" : "#45C49E"
            readonly property color roseBg: Qt.rgba(243 / 255, 201 / 255, 210 / 255, 0.16)
            readonly property color pane: Tokens.variant === Tokens.Light ? Qt.rgba(255 / 255, 250 / 255, 246 / 255, 0.86) : Qt.rgba(7 / 255, 8 / 255, 15 / 255, 0.80)
            readonly property color panelFill: root.isLight ? Qt.rgba(255 / 255, 250 / 255, 246 / 255, 0.94) : Qt.rgba(10 / 255, 13 / 255, 24 / 255, 0.90)
            readonly property color panelBorder: root.isLight ? ink.plateEdge : Qt.rgba(1, 1, 1, 0.14)
            // The right monolith's glass, rgba(14, 17, 30, 0.76) to rgba(9, 11, 20, 0.86) in the dark (games-v2-kit .glass).
            readonly property color glassTop: root.isLight ? root.pane : Qt.rgba(14 / 255, 17 / 255, 30 / 255, 0.76)
            readonly property color glassFoot: root.isLight ? root.pane : Qt.rgba(9 / 255, 11 / 255, 20 / 255, 0.86)
            readonly property color glassEdge: root.isLight ? ink.plateEdge : Qt.rgba(1, 1, 1, 0.13)
            readonly property color tileFill: root.isLight ? Qt.rgba(Tokens.text.r, Tokens.text.g, Tokens.text.b, 0.04) : Qt.rgba(1, 1, 1, 0.045)
            readonly property color tileEdge: root.isLight ? ink.plateEdge : Qt.rgba(1, 1, 1, 0.09)
            // The cover's own shape: the picture's, else the console's cover shape.
            readonly property real naturalRatio: coverProbe.status === Image.Ready && coverProbe.implicitHeight > 0 ? (coverProbe.implicitWidth / coverProbe.implicitHeight) : Math.max(0.55, Math.min(2.0, root.focusedCell && root.focusedCell.coverShape > 0 ? root.focusedCell.coverShape : 0.75))
            readonly property real coverHeadH: 30 * root.px
            readonly property real coverFootH: 140 * root.px
            readonly property real coverChromeH: root.coverHeadH + root.coverFootH
            readonly property real maxColW: Math.min(root.colW, 560 * root.px)
            readonly property real maxArtH: Math.max(120 * root.px, root.asideH - root.coverChromeH)
            readonly property real artW: Math.round(Math.min(root.maxColW, root.maxArtH * root.naturalRatio))
            readonly property real artH: Math.round(root.artW / root.naturalRatio)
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
            Image {
                id: coverProbe
                source: root.focusedCell ? root.focusedCell.cover : ""
                visible: false
                asynchronous: false
            }
            // Which console the section was last and which the focused game's was; each place is read only while its console still is.
            Repeater {
                id: consoleWatches
                model: Library.consoles
                Item {
                    id: consoleWatch
                    required property int index
                    required property string key
                    required property string engineName
                    required property bool libretro
                    required property string glow
                    readonly property bool here: consoleWatch.key === Browse.section
                    readonly property bool holds: root.focusedCell !== null && consoleWatch.key === root.focusedCell.consoleId
                    visible: false
                    Binding { when: consoleWatch.here; target: root; property: "consoleAt"; value: consoleWatch.index; restoreMode: Binding.RestoreNone }
                    Binding { when: consoleWatch.holds; target: root; property: "gameAt"; value: consoleWatch.index; restoreMode: Binding.RestoreNone }
                }
            }
            // The last top section, Settings, which the empty library's buttons open.
            Repeater {
                id: sectionKeys
                model: Library.sections
                Item {
                    id: sectionKey
                    required property int index
                    required property string key
                    visible: false
                    Binding { when: sectionKey.index === sectionKeys.count - 1; target: root; property: "settingsKey"; value: sectionKey.key }
                }
            }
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
                    visible: false
                    Binding { when: fItem.key === Browse.filter; target: root; property: "filterAt"; value: fItem.index }
                }
            }
            EclipseLandscape {
                id: stageSky
                objectName: "gamesBackdrop"
                // The card's top in board pixels, which frames the eclipse in the sky above it (games-v2-b:415-416).
                readonly property real cardTop: coverCard.y / root.px
                anchors.fill: parent
                unit: root.px
                pixelScale: canvas.unit
                dimmed: root.isLight
                vignette: false
                accentColor: root.noLibrary ? Tokens.coronaColor : root.systemGlow
                moonX: (root.stageX + root.colW / 2) / root.px
                moonY: Math.round(Math.max(118, Math.min(stageSky.cardTop / 2 + 10, stageSky.cardTop - 150)))
                moonR: stageSky.cardTop > 560 ? 80 : (stageSky.cardTop > 450 ? 70 : 58)
            }
            // The stage's veil over the sky, darker at its foot and its left edge (games-v2-b:263-268).
            Item {
                objectName: "gamesStageVeil"
                readonly property bool backdrop: true
                visible: !root.isLight && !root.noLibrary
                x: root.leftX + root.leftW
                y: 0
                width: parent.width - x
                height: parent.height
                Rectangle {
                    anchors.fill: parent
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: Qt.rgba(5 / 255, 7 / 255, 15 / 255, 0.40) }
                        GradientStop { position: 0.26; color: Qt.rgba(5 / 255, 7 / 255, 15 / 255, 0.04) }
                        GradientStop { position: 0.62; color: Qt.rgba(5 / 255, 7 / 255, 15 / 255, 0.20) }
                        GradientStop { position: 1.0; color: Qt.rgba(4 / 255, 6 / 255, 12 / 255, 0.88) }
                    }
                }
                Rectangle {
                    anchors.fill: parent
                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0.0; color: Qt.rgba(5 / 255, 7 / 255, 15 / 255, 0.50) }
                        GradientStop { position: 0.12; color: Qt.rgba(5 / 255, 7 / 255, 15 / 255, 0) }
                    }
                }
            }
            // The system's own aura round the eclipse, a ring of its glow just past the moon's limb.
            Shape {
                id: moonAura
                objectName: "gamesMoonAura"
                readonly property bool backdrop: true
                readonly property color paint: root.systemGlow
                readonly property real reach: stageSky.moonR * 3.4 * root.px
                visible: !root.noLibrary
                x: stageSky.moonX * root.px - moonAura.reach
                y: stageSky.moonY * root.px - moonAura.reach
                width: 2 * moonAura.reach
                height: width
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    strokeWidth: -1
                    fillGradient: RadialGradient {
                        centerX: moonAura.reach
                        centerY: moonAura.reach
                        centerRadius: moonAura.reach
                        focalX: moonAura.reach
                        focalY: moonAura.reach
                        focalRadius: 0
                        GradientStop { position: 0.0; color: Qt.rgba(moonAura.paint.r, moonAura.paint.g, moonAura.paint.b, 0) }
                        GradientStop { position: 0.28; color: Qt.rgba(moonAura.paint.r, moonAura.paint.g, moonAura.paint.b, 0) }
                        GradientStop { position: 0.31; color: Qt.rgba(moonAura.paint.r, moonAura.paint.g, moonAura.paint.b, root.isLight ? 0.30 : 0.42) }
                        GradientStop { position: 0.56; color: Qt.rgba(moonAura.paint.r, moonAura.paint.g, moonAura.paint.b, root.isLight ? 0.10 : 0.16) }
                        GradientStop { position: 1.0; color: Qt.rgba(moonAura.paint.r, moonAura.paint.g, moonAura.paint.b, 0) }
                    }
                    PathAngleArc {
                        centerX: moonAura.reach
                        centerY: moonAura.reach
                        radiusX: moonAura.reach
                        radiusY: moonAura.reach
                        startAngle: 0
                        sweepAngle: 360
                    }
                }
            }
            // The cover's pool of the system's glow on the ground beneath it (games-v2-b .b-ground).
            Shape {
                id: coverPool
                objectName: "gamesCoverPool"
                readonly property bool backdrop: true
                readonly property color paint: root.systemGlow
                readonly property real across: coverCard.width + 120 * root.px
                visible: coverCard.visible
                x: coverCard.x - 60 * root.px
                y: coverCard.y + coverCard.height - 60 * root.px
                width: coverPool.across
                height: coverPool.across
                // A circle's glow pressed flat to the ground's ellipse, 150 board pixels deep.
                transform: Scale { yScale: 150 * root.px / Math.max(1, coverPool.across) }
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    strokeWidth: -1
                    fillGradient: RadialGradient {
                        centerX: coverPool.across / 2
                        centerY: coverPool.across / 2
                        centerRadius: coverPool.across / 2
                        focalX: coverPool.across / 2
                        focalY: coverPool.across / 2
                        focalRadius: 0
                        GradientStop { position: 0.0; color: Qt.rgba(coverPool.paint.r, coverPool.paint.g, coverPool.paint.b, root.isLight ? 0.22 : 0.32) }
                        GradientStop { position: 0.6; color: Qt.rgba(coverPool.paint.r, coverPool.paint.g, coverPool.paint.b, root.isLight ? 0.08 : 0.12) }
                        GradientStop { position: 1.0; color: Qt.rgba(coverPool.paint.r, coverPool.paint.g, coverPool.paint.b, 0) }
                    }
                    PathAngleArc {
                        centerX: coverPool.across / 2
                        centerY: coverPool.across / 2
                        radiusX: coverPool.across / 2
                        radiusY: coverPool.across / 2
                        startAngle: 0
                        sweepAngle: 360
                    }
                }
            }
            // The sidebar's obsidian ground, ruled at its right edge, its top lit in the system's glow (games-v2-b:19-30).
            Rectangle {
                id: leftGround
                readonly property bool backdrop: true
                readonly property color paint: root.systemGlow
                visible: !root.noLibrary
                x: 0
                y: 0
                width: root.leftX + root.leftW
                height: parent.height
                clip: true
                gradient: Gradient {
                    GradientStop { position: 0.0; color: root.isLight ? Qt.rgba(Tokens.surface.r, Tokens.surface.g, Tokens.surface.b, 0.94) : "#0A0C16" }
                    GradientStop { position: 1.0; color: root.isLight ? Qt.rgba(Tokens.surface.r, Tokens.surface.g, Tokens.surface.b, 0.90) : "#080A12" }
                }
                Shape {
                    id: leftBloom
                    readonly property real reach: 0.48 * Math.hypot(0.70 * leftGround.width, 0.92 * leftGround.height)
                    x: 0.30 * leftGround.width - leftBloom.reach
                    y: 0.08 * leftGround.height - leftBloom.reach
                    width: 2 * leftBloom.reach
                    height: width
                    preferredRendererType: Shape.CurveRenderer
                    ShapePath {
                        strokeWidth: -1
                        fillGradient: RadialGradient {
                            centerX: leftBloom.reach
                            centerY: leftBloom.reach
                            centerRadius: leftBloom.reach
                            focalX: leftBloom.reach
                            focalY: leftBloom.reach
                            focalRadius: 0
                            GradientStop { position: 0.0; color: Qt.rgba(leftGround.paint.r, leftGround.paint.g, leftGround.paint.b, root.isLight ? 0.10 : 0.13) }
                            GradientStop { position: 1.0; color: Qt.rgba(leftGround.paint.r, leftGround.paint.g, leftGround.paint.b, 0) }
                        }
                        PathAngleArc {
                            centerX: leftBloom.reach
                            centerY: leftBloom.reach
                            radiusX: leftBloom.reach
                            radiusY: leftBloom.reach
                            startAngle: 0
                            sweepAngle: 360
                        }
                    }
                }
                Rectangle {
                    x: parent.width - width
                    width: 1 * root.px
                    height: parent.height
                    color: root.isLight ? ink.plateEdge : Qt.rgba(246 / 255, 231 / 255, 216 / 255, 0.12)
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
                        Binding { when: declared.button === PadGlyph.Back; target: root; property: "backWords"; value: declared.label }
                        Binding { when: declared.button === PadGlyph.Screensaver; target: root; property: "pageWords"; value: declared.label }
                        Binding { when: declared.button === PadGlyph.First; target: root; property: "letterWords"; value: declared.label }
                    }
                }
                Item {
                    x: -frame.safeX
                    y: -frame.safeY
                    width: root.width
                    height: root.height
                    Status {
                        id: status
                        objectName: "gamesStatus"
                        unit: root.px
                        controller: frame.controller
                        searchable: true
                        battery: true
                        glassColor: ink.glass
                        pixelScale: canvas.unit
                        x: root.width - 64 * root.px - width
                        y: 62 * root.px - height / 2
                        below: root.noLibrary ? onboardFolderBtn : filterCyclePill
                    }
                    // Left sidebar: crumb and console stepper, console identity, A-Z rail and the game list.
                    Item {
                        id: leftPane
                        objectName: "gamesSidebar"
                        visible: !root.noLibrary
                        x: 0
                        y: 0
                        width: root.leftX + root.leftW
                        height: root.workFoot
                        Item {
                            id: crumb
                            objectName: "gamesCrumb"
                            x: root.leftX + 6 * root.px
                            y: 48 * root.px - height / 2
                            width: crumbRow.implicitWidth
                            height: 32 * root.px
                            TapHandler { onTapped: Actions.back() }
                            Row {
                                id: crumbRow
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 12 * root.px
                                Brand {
                                    unit: root.px
                                    named: false
                                    side: 22
                                    anchors.verticalCenter: parent.verticalCenter
                                }
                                Line {
                                    objectName: "gamesCrumbWords"
                                    unit: root.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: Words.desktopConsolesHeading
                                    color: Tokens.text
                                    size: 15
                                    weight: Font.DemiBold
                                    spacing: 0.06 * 15
                                }
                            }
                        }
                        Rectangle {
                            id: stepper
                            objectName: "gamesConsoleStepper"
                            x: root.leftX + root.leftW - width
                            y: 48 * root.px - height / 2
                            width: stepRow.implicitWidth + 24 * root.px
                            height: 36 * root.px
                            radius: height / 2
                            color: ink.glass
                            border.width: 1 * root.px
                            border.color: ink.plateEdge
                            Row {
                                id: stepRow
                                anchors.centerIn: parent
                                spacing: 8 * root.px
                                Glyph {
                                    unit: root.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    button: PadGlyph.PageUp
                                    boxSide: 24
                                    wordSize: 11
                                    ink: Tokens.muted
                                }
                                Line {
                                    objectName: "gamesStepPrevious"
                                    unit: root.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: Math.min(implicitWidth, 120 * root.px)
                                    elide: Text.ElideRight
                                    text: Browse.previous
                                    color: Tokens.text
                                    size: 13
                                }
                                Rectangle {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 4 * root.px
                                    height: width
                                    radius: width / 2
                                    color: Tokens.muted
                                }
                                Line {
                                    objectName: "gamesStepNext"
                                    unit: root.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: Math.min(implicitWidth, 120 * root.px)
                                    elide: Text.ElideRight
                                    text: Browse.next
                                    color: Tokens.text
                                    size: 13
                                }
                                Glyph {
                                    unit: root.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    button: PadGlyph.PageDown
                                    boxSide: 24
                                    wordSize: 11
                                    ink: Tokens.muted
                                }
                            }
                            Item {
                                x: 0
                                width: parent.width / 2
                                height: parent.height
                                TapHandler { onTapped: Actions.stepSection(-1) }
                            }
                            Item {
                                x: parent.width / 2
                                width: parent.width / 2
                                height: parent.height
                                TapHandler { onTapped: Actions.stepSection(1) }
                            }
                        }
                        PlanetSphere {
                            id: sectionSphere
                            unit: root.px
                            visible: root.inConsole
                            planet: -2
                            engine: root.sectionEngine
                            libretro: root.sectionLibretro
                            side: 44
                            pixelScale: canvas.unit
                            x: root.leftX + 8 * root.px
                            y: 104 * root.px
                        }
                        Brand {
                            visible: !root.inConsole
                            unit: root.px
                            named: false
                            side: 40
                            x: root.leftX + 10 * root.px
                            y: 106 * root.px
                        }
                        Line {
                            id: heading
                            objectName: "gamesHeading"
                            unit: root.px
                            x: root.leftX + 72 * root.px
                            y: 84 * root.px
                            width: root.leftX + root.leftW - x
                            elide: Text.ElideRight
                            text: Browse.heading
                            color: Tokens.textStrong
                            size: 40
                            weight: Font.Bold
                        }
                        Row {
                            id: subRow
                            x: heading.x
                            y: 142 * root.px
                            spacing: 12 * root.px
                            Line {
                                objectName: "gamesCount"
                                unit: root.px
                                anchors.verticalCenter: parent.verticalCenter
                                text: Browse.countLine
                                color: Tokens.text
                                size: 17
                                weight: Font.DemiBold
                            }
                            Rectangle {
                                objectName: "gamesEngine"
                                visible: root.sectionEngine.length > 0
                                anchors.verticalCenter: parent.verticalCenter
                                width: sectionEngineRow.implicitWidth + 18 * root.px
                                height: 26 * root.px
                                radius: height / 2
                                color: Qt.rgba(root.sectionSystemGlow.r, root.sectionSystemGlow.g, root.sectionSystemGlow.b, 0.18)
                                border.width: 1 * root.px
                                border.color: Qt.rgba(root.sectionSystemGlow.r, root.sectionSystemGlow.g, root.sectionSystemGlow.b, 0.50)
                                Row {
                                    id: sectionEngineRow
                                    anchors.centerIn: parent
                                    spacing: 5 * root.px
                                    Line {
                                        id: sectionEngineWords
                                        unit: root.px
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: root.sectionEngine
                                        color: root.sectionCoreInk
                                        size: 12
                                        weight: Font.Bold
                                    }
                                    CoreSymbol {
                                        objectName: "gamesEngineSymbol"
                                        anchors.verticalCenter: parent.verticalCenter
                                        name: root.sectionEngine
                                        libretro: root.sectionLibretro
                                        unit: root.px
                                        side: 13
                                        fallbackInk: root.sectionCoreInk
                                        cut: Tokens.surface
                                    }
                                }
                            }
                            Walkable {
                                id: filterCyclePill
                                objectName: "gamesFilterCycle"
                                controller: frame.controller
                                anchors.verticalCenter: parent.verticalCenter
                                height: 32 * root.px
                                width: Math.min(220 * root.px, filterCycleTxt.implicitWidth + 28 * root.px)
                                Accessible.name: filterCycleTxt.text
                                onActivated: {
                                    if (filterItems.count > 0) {
                                        const item = filterItems.itemAt((root.filterAt + 1) % filterItems.count)
                                        if (item)
                                            Actions.setFilter(item.key)
                                    }
                                }
                                KeyNavigation.up: status.search
                                KeyNavigation.down: listCells.count > 0 ? listCells : emptyFilterBtn
                                Rectangle {
                                    anchors.fill: parent
                                    radius: height / 2
                                    color: ink.glass
                                    border.width: 1 * root.px
                                    border.color: ink.pillLine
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
                                    size: 13
                                    weight: Font.Medium
                                }
                                FocusRing { anchors.fill: parent; radius: height / 2; pixelScale: canvas.unit; visible: filterCyclePill.activeFocus }
                            }
                        }
                        Rectangle {
                            x: root.leftX
                            y: 188 * root.px
                            width: root.leftW
                            height: 1 * root.px
                            color: ink.plateEdge
                        }
                        // Far-left A-Z jump rail: LT, the shown letters, RT.
                        Rectangle {
                            id: azRail
                            objectName: "gamesRail"
                            readonly property string activeLetter: Browse.letter
                            readonly property real letterH: Math.max(18 * root.px, Math.min(30 * root.px, Math.floor((azRail.height - 150 * root.px) / Math.max(1, letters.count))))
                            visible: listCells.count > 0
                            x: root.leftX
                            y: root.workTop
                            width: root.railW
                            height: root.workFoot - root.workTop
                            radius: 14 * root.px
                            color: root.isLight ? Qt.rgba(ink.ground.r, ink.ground.g, ink.ground.b, 0.5) : Qt.rgba(1, 1, 1, 0.03)
                            border.width: 1 * root.px
                            border.color: root.isLight ? ink.plateEdge : Qt.rgba(1, 1, 1, 0.07)
                            Glyph {
                                id: railFirst
                                unit: root.px
                                anchors.horizontalCenter: parent.horizontalCenter
                                y: 12 * root.px
                                button: PadGlyph.First
                                boxSide: 26
                                wordSize: 11
                                ring: root.isLight ? Tokens.border : Qt.rgba(246 / 255, 231 / 255, 216 / 255, 0.26)
                                ink: root.coronaInk
                                Rectangle {
                                    z: -1
                                    anchors.fill: parent
                                    radius: railFirst.corner
                                    color: Qt.rgba(246 / 255, 231 / 255, 216 / 255, root.isLight ? 0 : 0.12)
                                }
                            }
                            Column {
                                anchors.centerIn: parent
                                spacing: 0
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
                                        width: root.railW
                                        height: azRail.letterH
                                        Accessible.name: letterBtn.letter
                                        Binding { when: letterBtn.active; target: root; property: "letterAt"; value: letterBtn.index }
                                        onActivated: if (letterBtn.index !== root.letterAt) Actions.stepLetter(letterBtn.index - root.letterAt)
                                        KeyNavigation.right: listCells
                                        KeyNavigation.up: letterBtn.index > 0 ? letters.itemAt(letterBtn.index - 1) : filterCyclePill
                                        KeyNavigation.down: letterBtn.index + 1 < letters.count ? letters.itemAt(letterBtn.index + 1) : null
                                        Glow {
                                            visible: letterBtn.active && !root.isLight
                                            anchors.fill: letterDisc
                                            radius: width / 2
                                            color: Qt.rgba(246 / 255, 231 / 255, 216 / 255, 0.45)
                                            blur: 12 * root.px
                                            spread: 0
                                            pixelScale: canvas.unit
                                        }
                                        Rectangle {
                                            id: letterDisc
                                            anchors.centerIn: parent
                                            width: Math.min(parent.width - 14 * root.px, parent.height)
                                            height: width
                                            radius: width / 2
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
                                        FocusRing { anchors.fill: parent; radius: height / 2; pixelScale: canvas.unit; visible: letterBtn.activeFocus }
                                    }
                                }
                            }
                            Column {
                                anchors.horizontalCenter: parent.horizontalCenter
                                y: parent.height - height - 10 * root.px
                                spacing: 4 * root.px
                                Glyph {
                                    id: railLast
                                    unit: root.px
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    button: PadGlyph.Last
                                    boxSide: 26
                                    wordSize: 11
                                    ring: root.isLight ? Tokens.border : Qt.rgba(246 / 255, 231 / 255, 216 / 255, 0.26)
                                    ink: root.coronaInk
                                    Rectangle {
                                        z: -1
                                        anchors.fill: parent
                                        radius: railLast.corner
                                        color: Qt.rgba(246 / 255, 231 / 255, 216 / 255, root.isLight ? 0 : 0.12)
                                    }
                                }
                                Line {
                                    unit: root.px
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    visible: root.letterWords.length > 0
                                    width: Math.min(implicitWidth, root.railW - 4 * root.px)
                                    elide: Text.ElideRight
                                    text: root.letterWords
                                    color: Tokens.muted
                                    size: 11
                                }
                            }
                        }
                        // The game list: one frosted row a game, the focused one lit in the corona.
                        GridView {
                            id: listCells
                            objectName: "gamesGrid"
                            visible: listCells.count > 0
                            x: root.listX - root.reach
                            y: root.workTop - root.reach
                            width: root.listW + 2 * root.reach
                            height: root.rowsHeight + 2 * root.reach
                            leftMargin: root.reach
                            rightMargin: root.reach
                            topMargin: root.reach
                            bottomMargin: root.reach
                            clip: true
                            cellWidth: root.listW
                            cellHeight: root.rowH + root.rowGap
                            focus: !root.noLibrary && listCells.count > 0
                            highlightFollowsCurrentItem: false
                            keyNavigationEnabled: true
                            boundsBehavior: Flickable.StopAtBounds
                            model: Browse.games
                            readonly property real pitch: root.rowH + root.rowGap
                            readonly property int lastFirst: Math.max(0, listCells.count - root.rowsShown)
                            property int firstRow: 0
                            readonly property int focusRow: Math.max(0, listCells.currentIndex)
                            onFocusRowChanged: listCells.firstRow = Math.max(0, Math.min(listCells.firstRow, listCells.focusRow), listCells.focusRow - root.rowsShown + 1)
                            signal placeRows()
                            onPlaceRows: listCells.contentY = listCells.originY - listCells.topMargin + listCells.pitch * listCells.firstRow
                            onFirstRowChanged: listCells.placeRows()
                            onHeightChanged: listCells.placeRows()
                            onWidthChanged: listCells.placeRows()
                            onOriginYChanged: listCells.placeRows()
                            onVisibleChanged: if (listCells.visible) listCells.placeRows()
                            onCountChanged: {
                                if (listCells.firstRow > listCells.lastFirst)
                                    listCells.firstRow = listCells.lastFirst
                                listCells.placeRows()
                            }
                            onMovementEnded: {
                                listCells.firstRow = Math.max(0, Math.min(listCells.lastFirst, Math.round((listCells.contentY - listCells.originY + listCells.topMargin) / listCells.pitch)))
                                listCells.placeRows()
                            }
                            WheelHandler {
                                onWheel: (event) => {
                                    const notches = Math.max(1, Math.round(Math.abs(event.angleDelta.y) / 120))
                                    listCells.firstRow = Math.max(0, Math.min(listCells.lastFirst, listCells.firstRow + (event.angleDelta.y < 0 ? notches : -notches)))
                                    event.accepted = true
                                }
                            }
                            Keys.onLeftPressed: if (letters.count > 0) letters.itemAt(Math.min(root.letterAt, letters.count - 1)).forceActiveFocus()
                            Keys.onRightPressed: if (favBadgeBtn.visible) favBadgeBtn.forceActiveFocus()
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
                                readonly property bool current: rowCell.GridView.isCurrentItem
                                readonly property bool lit: rowCell.current && listCells.activeFocus
                                readonly property bool paused: Session.hasGame && Session.key === rowCell.key
                                visible: listCells.moving || (rowCell.index >= listCells.firstRow && rowCell.index < listCells.firstRow + root.rowsShown)
                                controller: frame.controller
                                objectName: "gamesTile." + rowCell.index
                                Accessible.name: rowCell.title
                                width: root.listW
                                height: root.rowH
                                z: rowCell.lit ? 1 : 0
                                onActivated: Actions.play(rowCell.key)
                                onActiveFocusChanged: if (rowCell.activeFocus) Actions.focus(rowCell.key)
                                Glow {
                                    visible: rowCell.current
                                    anchors.fill: parent
                                    radius: 14 * root.px
                                    color: Qt.rgba(240 / 255, 180 / 255, 196 / 255, root.isLight ? 0.30 : 0.36)
                                    blur: 28 * root.px
                                    offsetY: 8 * root.px
                                    pixelScale: canvas.unit
                                }
                                Rectangle {
                                    objectName: "gamesRowFill." + rowCell.index
                                    anchors.fill: parent
                                    radius: 14 * root.px
                                    color: rowCell.current ? Tokens.accent : (rowCell.hovered ? ink.glass : "transparent")
                                    border.width: rowCell.current ? 0 : 1 * root.px
                                    border.color: rowCell.hovered ? ink.plateEdge : "transparent"
                                }
                                Star {
                                    unit: root.px
                                    visible: rowCell.favourite
                                    side: 18
                                    x: 22 * root.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    ink: rowCell.current ? Tokens.overAccent : Tokens.accent
                                }
                                Line {
                                    objectName: "tileTitle." + rowCell.index
                                    unit: root.px
                                    x: 56 * root.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: parent.width - x - (rowBadge.visible ? rowBadge.width + 16 * root.px : 0) - 16 * root.px
                                    text: rowCell.title
                                    elide: Text.ElideRight
                                    color: rowCell.current ? Tokens.overAccent : (root.isLight ? Tokens.text : Tokens.muted)
                                    size: 21
                                    weight: rowCell.current ? Font.Bold : Font.Normal
                                }
                                Rectangle {
                                    id: rowBadge
                                    objectName: "gamesTileBadge." + rowCell.index
                                    visible: rowCell.paused || rowCell.discCount > 1 || rowCell.patched
                                    x: parent.width - width - 14 * root.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: rowBadgeWords.implicitWidth + 18 * root.px
                                    height: 24 * root.px
                                    radius: height / 2
                                    color: rowCell.current ? Qt.rgba(Tokens.overAccent.r, Tokens.overAccent.g, Tokens.overAccent.b, 0.12) : ink.glass
                                    border.width: 1 * root.px
                                    border.color: rowCell.current ? Qt.rgba(Tokens.overAccent.r, Tokens.overAccent.g, Tokens.overAccent.b, 0.3) : ink.plateEdge
                                    Line {
                                        id: rowBadgeWords
                                        unit: root.px
                                        anchors.centerIn: parent
                                        text: rowCell.paused ? Words.desktopPausedStatus : (rowCell.patched ? Words.bigPicturePatchedLabel : Words.line([Words.count(rowCell.discCount), Words.bigPictureDiscLabel]))
                                        color: rowCell.current ? Tokens.overAccent : Tokens.text
                                        size: 12
                                        weight: Font.DemiBold
                                    }
                                }
                                FocusRing {
                                    objectName: "gamesRing." + rowCell.index
                                    visible: rowCell.lit
                                    anchors.fill: parent
                                    radius: 14 * root.px
                                    gap: 0
                                    thickness: 2 * root.px
                                    glowColor: Qt.rgba(root.systemGlow.r, root.systemGlow.g, root.systemGlow.b, 0.50)
                                    glowBlur: 26 * root.px
                                    glowSpread: 3 * root.px
                                    bandRadius: 14 * root.px
                                    pixelScale: canvas.unit
                                }
                            }
                        }
                        // An empty filter or search: the list's words and the reset pill.
                        Column {
                            visible: listCells.count === 0
                            x: root.listX + 24 * root.px
                            y: root.workTop + 220 * root.px
                            width: root.listW - 48 * root.px
                            spacing: 18 * root.px
                            Line {
                                objectName: "emptyFilterHeading"
                                unit: root.px
                                width: parent.width
                                horizontalAlignment: Text.AlignHCenter
                                wrapMode: Text.Wrap
                                text: Browse.emptyWords
                                color: Tokens.textStrong
                                size: 26
                                weight: Font.DemiBold
                            }
                            Pill {
                                id: emptyFilterBtn
                                objectName: "gamesClearFilters"
                                focus: !root.noLibrary && listCells.count === 0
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
                                onActivated: Actions.setFilter(filterItems.count > 0 ? filterItems.itemAt(0).key : "")
                            }
                        }
                        // The counter bar: the sort in force and where the focus is in the list.
                        Rectangle {
                            visible: listCells.count > 0
                            x: root.listX
                            y: root.workFoot - root.counterH + 6 * root.px
                            width: root.listW
                            height: 1 * root.px
                            color: ink.plateEdge
                        }
                        Item {
                            id: sortWrap
                            objectName: "gamesSort"
                            visible: !root.noLibrary
                            x: root.listX + 6 * root.px
                            y: root.workFoot - height
                            width: Math.min(sortWords.implicitWidth, root.listW - counterWords.width - 40 * root.px)
                            height: 30 * root.px
                            TapHandler { onTapped: Actions.stepSort(1) }
                            Line {
                                id: sortWords
                                objectName: "gamesSortWords"
                                unit: root.px
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width
                                elide: Text.ElideRight
                                text: Browse.sortLine.length > 0 ? Browse.sortLine : Words.desktopSortLabel
                                capitalization: Font.AllUppercase
                                color: Tokens.muted
                                size: 13
                                spacing: 0.06 * 13
                            }
                        }
                        Line {
                            id: counterWords
                            objectName: "gamesCounter"
                            visible: listCells.count > 0
                            unit: root.px
                            x: root.listX + root.listW - width - 6 * root.px
                            y: root.workFoot - 15 * root.px - height / 2
                            text: Words.line([String(listCells.currentIndex + 1), String(listCells.count)])
                            color: Tokens.text
                            size: 13
                            weight: Font.DemiBold
                        }
                    }
                    // Centre column: the focused game's cover at its own shape, anchored to the monolith's foot.
                    Item {
                        id: coverCard
                        objectName: "gamesCoverMonolith"
                        readonly property real artW: root.artW
                        readonly property real artH: root.artH
                        visible: !root.noLibrary && root.focusedCell !== null
                        width: Math.max(230 * root.px, root.artW)
                        height: root.artH + root.coverChromeH
                        x: root.stageX + (root.colW - width) / 2
                        y: rightMonolith.y + rightMonolith.height - height
                        Glow {
                            visible: !root.isLight
                            anchors.fill: parent
                            radius: 26 * root.px
                            color: Qt.rgba(0, 0, 0, 0.72)
                            blur: 64 * root.px
                            offsetY: 28 * root.px
                            pixelScale: canvas.unit
                        }
                        Glow {
                            objectName: "gamesCoverGlow"
                            readonly property color paint: root.systemGlow
                            anchors.fill: parent
                            radius: 26 * root.px
                            color: Qt.rgba(root.systemGlow.r, root.systemGlow.g, root.systemGlow.b, root.isLight ? 0.34 : 0.46)
                            blur: 48 * root.px
                            spread: 5 * root.px
                            pixelScale: canvas.unit
                        }
                        Rectangle {
                            visible: !root.isLight
                            anchors.fill: parent
                            anchors.margins: -6 * root.px
                            radius: 32 * root.px
                            color: Qt.rgba(246 / 255, 231 / 255, 216 / 255, 0.14)
                        }
                        Rectangle {
                            anchors.fill: parent
                            radius: 26 * root.px
                            color: root.isLight ? root.pane : Qt.rgba(9 / 255, 11 / 255, 20 / 255, 0.90)
                            border.width: 2.5 * root.px
                            border.color: Tokens.coronaColor
                        }
                        Item {
                            id: coverHead
                            objectName: "gamesConsole"
                            readonly property string tagText: root.focusedCell ? root.focusedCell.consoleName : ""
                            x: 2.5 * root.px
                            y: 2.5 * root.px
                            width: parent.width - 5 * root.px
                            height: root.coverHeadH - 2.5 * root.px
                            Line {
                                objectName: "gamesConsoleWords"
                                unit: root.px
                                x: 14 * root.px
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width - 28 * root.px
                                elide: Text.ElideRight
                                text: coverHead.tagText
                                capitalization: Font.AllUppercase
                                color: root.coronaInk
                                size: 11
                                weight: Font.Bold
                                spacing: 0.14 * 11
                            }
                            Rectangle {
                                objectName: "gamesConsoleBand"
                                y: parent.height - height
                                width: parent.width
                                height: 2 * root.px
                                color: root.systemGlow
                            }
                        }
                        RoundPicture {
                            id: coverArt
                            objectName: "gamesCoverArt"
                            x: (parent.width - width) / 2
                            y: root.coverHeadH
                            width: root.artW
                            height: root.artH
                            radius: 0
                            crop: false
                            pixelScale: canvas.unit
                            source: root.focusedCell ? root.focusedCell.cover : ""
                        }
                        // No cover: the game's core's planet in the cover's place; its tint is the game's system glow.
                        PlanetSphere {
                            id: coverSphere
                            visible: root.focusedCell !== null && root.focusedCell.cover.length === 0
                            unit: root.px
                            planet: -2
                            engine: root.gameEngine
                            libretro: root.gameLibretro
                            side: 72
                            pixelScale: canvas.unit
                            x: coverArt.x + (coverArt.width - width) / 2
                            y: coverArt.y + (coverArt.height - height) / 2
                        }
                        Row {
                            objectName: "gamesCoverBadges"
                            x: 14 * root.px
                            y: coverArt.y + coverArt.height - height - 12 * root.px
                            width: parent.width - 28 * root.px
                            spacing: 8 * root.px
                            Rectangle {
                                objectName: "gamesCoverState"
                                visible: root.focusedPaused || (root.focusedCell !== null && root.focusedCell.statesCount > 0)
                                width: coverStateRow.implicitWidth + 20 * root.px
                                height: 28 * root.px
                                radius: height / 2
                                color: ink.glass
                                border.width: 1 * root.px
                                border.color: root.isLight ? ink.plateEdge : Qt.rgba(1, 1, 1, 0.16)
                                Row {
                                    id: coverStateRow
                                    anchors.centerIn: parent
                                    spacing: 7 * root.px
                                    Rectangle {
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: 7 * root.px
                                        height: width
                                        radius: width / 2
                                        color: root.focusedPaused ? Tokens.attention : root.successInk
                                    }
                                    Line {
                                        unit: root.px
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: Words.line([root.focusedPaused ? Words.desktopPausedStatus : "", root.focusedCell && root.focusedCell.statesCount > 0 ? Words.line([Words.count(root.focusedCell.statesCount), Words.desktopStripStates]) : ""])
                                        color: Tokens.textStrong
                                        size: 12
                                        weight: Font.DemiBold
                                    }
                                }
                            }
                            Rectangle {
                                objectName: "gamesCoverFavourite"
                                visible: root.focusedCell !== null && root.focusedCell.favourite
                                width: coverFavRow.implicitWidth + 20 * root.px
                                height: 28 * root.px
                                radius: height / 2
                                color: ink.glass
                                border.width: 1 * root.px
                                border.color: root.isLight ? ink.plateEdge : Qt.rgba(246 / 255, 231 / 255, 216 / 255, 0.40)
                                Row {
                                    id: coverFavRow
                                    anchors.centerIn: parent
                                    spacing: 6 * root.px
                                    Star {
                                        unit: root.px
                                        side: 13
                                        anchors.verticalCenter: parent.verticalCenter
                                        ink: Tokens.accent
                                    }
                                    Line {
                                        unit: root.px
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: Words.desktopUnfavouriteLabel
                                        color: root.coronaInk
                                        size: 12
                                        weight: Font.DemiBold
                                    }
                                }
                            }
                        }
                        // The glass foot: the title, its stars and core, and the favourite button.
                        Item {
                            id: coverFoot
                            x: 0
                            y: root.coverHeadH + root.artH
                            width: parent.width
                            height: root.coverFootH
                            clip: true
                            // Dark glass, its bottom corners the card's, lit from below in the system's glow (games-v2-b .b-foot, .b-foot-hue).
                            Rectangle {
                                readonly property bool backdrop: true
                                x: 2.5 * root.px
                                y: -radius
                                width: parent.width - 5 * root.px
                                height: parent.height + radius - 2.5 * root.px
                                radius: 23.5 * root.px
                                gradient: Gradient {
                                    GradientStop { position: 0.0; color: root.isLight ? root.pane : Qt.rgba(16 / 255, 19 / 255, 32 / 255, 0.96) }
                                    GradientStop { position: 1.0; color: root.isLight ? root.pane : Qt.rgba(8 / 255, 10 / 255, 18 / 255, 0.98) }
                                }
                            }
                            Shape {
                                id: footHue
                                objectName: "gamesCoverFootHue"
                                readonly property bool backdrop: true
                                readonly property color paint: root.systemGlow
                                x: -0.2 * parent.width
                                y: parent.height - 70 * root.px
                                width: 1.4 * parent.width
                                height: width
                                transform: Scale { yScale: 160 * root.px / Math.max(1, footHue.width) }
                                preferredRendererType: Shape.CurveRenderer
                                ShapePath {
                                    strokeWidth: -1
                                    fillGradient: RadialGradient {
                                        centerX: footHue.width / 2
                                        centerY: footHue.width / 2
                                        centerRadius: footHue.width / 2
                                        focalX: footHue.width / 2
                                        focalY: footHue.width / 2
                                        focalRadius: 0
                                        GradientStop { position: 0.0; color: Qt.rgba(footHue.paint.r, footHue.paint.g, footHue.paint.b, root.isLight ? 0.18 : 0.30) }
                                        GradientStop { position: 0.55; color: Qt.rgba(footHue.paint.r, footHue.paint.g, footHue.paint.b, root.isLight ? 0.06 : 0.12) }
                                        GradientStop { position: 1.0; color: Qt.rgba(footHue.paint.r, footHue.paint.g, footHue.paint.b, 0) }
                                    }
                                    PathAngleArc {
                                        centerX: footHue.width / 2
                                        centerY: footHue.width / 2
                                        radiusX: footHue.width / 2
                                        radiusY: footHue.width / 2
                                        startAngle: 0
                                        sweepAngle: 360
                                    }
                                }
                            }
                            Rectangle {
                                x: 2.5 * root.px
                                width: parent.width - 5 * root.px
                                height: 1 * root.px
                                color: root.isLight ? ink.plateEdge : Qt.rgba(246 / 255, 231 / 255, 216 / 255, 0.18)
                            }
                            Line {
                                id: coverEyebrow
                                unit: root.px
                                x: 20 * root.px
                                y: 18 * root.px
                                width: parent.width - 40 * root.px
                                elide: Text.ElideRight
                                text: Words.line([root.focusedCell ? root.focusedCell.consoleName : "", root.focusedYear])
                                capitalization: Font.AllUppercase
                                color: root.isLight ? Tokens.muted : ink.rose
                                size: 11
                                weight: Font.Bold
                                spacing: 0.14 * 11
                            }
                            Line {
                                id: titleWords
                                objectName: "gamesTitle"
                                unit: root.px
                                x: 20 * root.px
                                y: 40 * root.px
                                width: parent.width - x - (coverCore.visible ? coverCore.width + 12 * root.px : 0) - 20 * root.px
                                text: root.focusedCell ? root.focusedCell.title : ""
                                elide: Text.ElideRight
                                color: Tokens.textStrong
                                size: 28
                                weight: Font.Bold
                            }
                            Rectangle {
                                id: coverCore
                                objectName: "gamesCoverCore"
                                visible: root.gameEngine.length > 0
                                x: parent.width - width - 20 * root.px
                                y: titleWords.y + (titleWords.height - height) / 2
                                width: coverCoreRow.implicitWidth + 18 * root.px
                                height: 24 * root.px
                                radius: height / 2
                                color: Qt.rgba(root.gameSystemGlow.r, root.gameSystemGlow.g, root.gameSystemGlow.b, 0.16)
                                border.width: 1 * root.px
                                border.color: Qt.rgba(root.gameSystemGlow.r, root.gameSystemGlow.g, root.gameSystemGlow.b, 0.50)
                                Row {
                                    id: coverCoreRow
                                    anchors.centerIn: parent
                                    spacing: 5 * root.px
                                    Line {
                                        id: coverCoreWords
                                        unit: root.px
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: root.gameEngine
                                        color: root.gameCoreInk
                                        size: 12
                                        weight: Font.Bold
                                    }
                                    CoreSymbol {
                                        objectName: "gamesCoverCoreSymbol"
                                        anchors.verticalCenter: parent.verticalCenter
                                        name: root.gameEngine
                                        libretro: root.gameLibretro
                                        unit: root.px
                                        side: 13
                                        fallbackInk: root.gameCoreInk
                                        cut: Tokens.surface
                                    }
                                }
                            }
                            Row {
                                id: coverStars
                                objectName: "gamesStars"
                                x: 20 * root.px
                                y: 96 * root.px
                                spacing: 4 * root.px
                                Repeater {
                                    model: 5
                                    Star {
                                        required property int index
                                        unit: root.px
                                        side: 16
                                        y: (coverStars.height - height) / 2
                                        on: root.focusedCell !== null && root.focusedCell.rating * 5 >= index + 0.5
                                        ink: Tokens.accent
                                    }
                                }
                                Line {
                                    unit: root.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    visible: root.focusedCell !== null && root.focusedCell.rating > 0
                                    text: root.focusedCell ? (root.focusedCell.rating * 5).toFixed(1) : ""
                                    color: Tokens.text
                                    size: 14
                                    weight: Font.DemiBold
                                }
                            }
                            Walkable {
                                id: favBadgeBtn
                                objectName: "gamesFavBtn"
                                controller: frame.controller
                                x: parent.width - width - 16 * root.px
                                y: coverStars.y + (coverStars.height - height) / 2
                                height: 32 * root.px
                                width: favRow.implicitWidth + 20 * root.px
                                Accessible.name: favWords.text
                                KeyNavigation.left: listCells.count > 0 ? listCells : null
                                KeyNavigation.up: status.search
                                onActivated: Actions.favourite(root.focusedCell?.key ?? "")
                                Rectangle {
                                    anchors.fill: parent
                                    radius: height / 2
                                    color: root.focusedCell && root.focusedCell.favourite ? root.roseBg : "transparent"
                                    border.width: 1 * root.px
                                    border.color: root.focusedCell && root.focusedCell.favourite ? Qt.rgba(246 / 255, 231 / 255, 216 / 255, root.isLight ? 0 : 0.40) : (root.isLight ? ink.pillLine : "transparent")
                                }
                                Row {
                                    id: favRow
                                    anchors.centerIn: parent
                                    spacing: 7 * root.px
                                    Glyph {
                                        unit: root.px
                                        anchors.verticalCenter: parent.verticalCenter
                                        button: PadGlyph.Search
                                        side: 20
                                        letterSize: 11
                                        padding: 5
                                        ink: root.coronaInk
                                    }
                                    Line {
                                        id: favWords
                                        unit: root.px
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: root.focusedCell && root.focusedCell.favourite ? Words.desktopUnfavouriteLabel : Words.desktopFavouriteLabel
                                        color: root.coronaInk
                                        size: 13
                                        weight: Font.DemiBold
                                    }
                                }
                                FocusRing { anchors.fill: parent; radius: height / 2; pixelScale: canvas.unit; visible: favBadgeBtn.activeFocus }
                            }
                        }
                    }
                    // Right monolith: the 16:9 preview stage, six facts and the synopsis.
                    Glow {
                        visible: rightMonolith.visible && !root.isLight
                        x: rightMonolith.x
                        y: rightMonolith.y
                        width: rightMonolith.width
                        height: rightMonolith.height
                        radius: rightMonolith.radius
                        color: Qt.rgba(0, 0, 0, 0.62)
                        blur: 72 * root.px
                        offsetY: 28 * root.px
                        pixelScale: canvas.unit
                    }
                    Rectangle {
                        id: rightMonolith
                        objectName: "gamesAside"
                        readonly property real pad: 22 * root.px
                        readonly property real innerW: rightMonolith.width - 2 * rightMonolith.pad
                        visible: !root.noLibrary && root.focusedCell !== null
                        x: root.asideX
                        y: root.asideY
                        width: root.asideW
                        height: root.asideH
                        radius: 26 * root.px
                        gradient: Gradient {
                            GradientStop { position: 0.0; color: root.glassTop }
                            GradientStop { position: 1.0; color: root.glassFoot }
                        }
                        border.width: 1 * root.px
                        border.color: root.glassEdge
                        Row {
                            x: rightMonolith.pad
                            y: 18 * root.px
                            height: 34 * root.px
                            spacing: 10 * root.px
                            Rectangle {
                                anchors.verticalCenter: parent.verticalCenter
                                width: 8 * root.px
                                height: width
                                radius: width / 2
                                color: root.mediaAt === 0 ? root.successInk : Tokens.muted
                            }
                            Line {
                                objectName: "gamesMediaWords"
                                unit: root.px
                                anchors.verticalCenter: parent.verticalCenter
                                text: root.mediaAt === 0 ? (root.previewMuted ? Words.desktopIdleStatus : Words.desktopRunningStatus) : Words.desktopStripShot
                                color: Tokens.textStrong
                                size: 15
                                weight: Font.DemiBold
                            }
                        }
                        // Video, fanart, cover: the source the stage shows, lit.
                        Rectangle {
                            id: mediaSource
                            objectName: "gamesMediaSource"
                            x: rightMonolith.width - rightMonolith.pad - width
                            y: 18 * root.px
                            width: mediaRow.implicitWidth + 8 * root.px
                            height: 34 * root.px
                            radius: height / 2
                            color: ink.glass
                            border.width: 1 * root.px
                            border.color: ink.plateEdge
                            Row {
                                id: mediaRow
                                anchors.centerIn: parent
                                spacing: 4 * root.px
                                Repeater {
                                    model: 3
                                    Rectangle {
                                        id: mediaChip
                                        required property int index
                                        readonly property bool lit: root.mediaAt === mediaChip.index
                                        readonly property color mark: mediaChip.lit ? Tokens.overAccent : Tokens.muted
                                        objectName: "gamesMediaChip." + mediaChip.index
                                        width: 40 * root.px
                                        height: 26 * root.px
                                        radius: height / 2
                                        color: mediaChip.lit ? Tokens.accent : "transparent"
                                        Shape {
                                            visible: mediaChip.index === 0
                                            anchors.centerIn: parent
                                            width: 10 * root.px
                                            height: 12 * root.px
                                            preferredRendererType: Shape.CurveRenderer
                                            ShapePath {
                                                fillColor: mediaChip.mark
                                                strokeColor: "transparent"
                                                startX: 0
                                                startY: 0
                                                PathLine { x: 10 * root.px; y: 6 * root.px }
                                                PathLine { x: 0; y: 12 * root.px }
                                                PathLine { x: 0; y: 0 }
                                            }
                                        }
                                        Rectangle {
                                            visible: mediaChip.index === 1
                                            anchors.centerIn: parent
                                            width: 18 * root.px
                                            height: 11 * root.px
                                            radius: 2 * root.px
                                            color: "transparent"
                                            border.width: 1.6 * root.px
                                            border.color: mediaChip.mark
                                        }
                                        Rectangle {
                                            visible: mediaChip.index === 2
                                            anchors.centerIn: parent
                                            width: 10 * root.px
                                            height: 14 * root.px
                                            radius: 2 * root.px
                                            color: "transparent"
                                            border.width: 1.6 * root.px
                                            border.color: mediaChip.mark
                                        }
                                    }
                                }
                            }
                        }
                        Glow {
                            objectName: "gamesPreviewGlow"
                            x: previewVideoWrap.x
                            y: previewVideoWrap.y
                            width: previewVideoWrap.width
                            height: previewVideoWrap.height
                            radius: previewVideoWrap.radius
                            color: Qt.rgba(root.systemGlow.r, root.systemGlow.g, root.systemGlow.b, root.isLight ? 0.18 : 0.24)
                            blur: 40 * root.px
                            spread: 0
                            pixelScale: canvas.unit
                        }
                        Rectangle {
                            id: previewVideoWrap
                            objectName: "gamesPreviewStage"
                            x: rightMonolith.pad
                            y: 64 * root.px
                            width: rightMonolith.innerW
                            height: Math.round(rightMonolith.innerW * 9 / 16)
                            radius: 18 * root.px
                            color: ink.ground
                            border.width: 1 * root.px
                            border.color: ink.plateEdge
                            clip: true
                            RoundPicture {
                                objectName: "gamesPreviewArt"
                                readonly property bool backdrop: true
                                anchors.fill: parent
                                radius: 18 * root.px
                                crop: true
                                opacity: root.mediaAt === 2 ? 0.32 : 1
                                pixelScale: canvas.unit
                                source: root.focusedArt
                            }
                            Rectangle {
                                visible: root.mediaAt === 2
                                anchors.fill: parent
                                radius: 18 * root.px
                                color: Qt.rgba(ink.ground.r, ink.ground.g, ink.ground.b, 0.55)
                            }
                            RoundPicture {
                                objectName: "gamesPreviewCover"
                                visible: root.mediaAt === 2
                                anchors.fill: parent
                                anchors.margins: 18 * root.px
                                radius: 0
                                crop: false
                                pixelScale: canvas.unit
                                source: visible && root.focusedCell ? root.focusedCell.cover : ""
                            }
                            Rectangle {
                                objectName: "gamesPreviewMute"
                                visible: root.mediaAt === 0
                                x: parent.width - width - 12 * root.px
                                y: 12 * root.px
                                width: muteWords.implicitWidth + 20 * root.px
                                height: 26 * root.px
                                radius: height / 2
                                color: ink.glass
                                TapHandler { onTapped: root.previewMuted = !root.previewMuted }
                                Line {
                                    id: muteWords
                                    unit: root.px
                                    anchors.centerIn: parent
                                    text: root.previewMuted ? Words.desktopIdleStatus : Words.desktopRunningStatus
                                    color: Tokens.text
                                    size: 11
                                }
                            }
                        }
                        Rectangle {
                            x: previewVideoWrap.x - 1.5 * root.px
                            y: previewVideoWrap.y - 1.5 * root.px
                            width: previewVideoWrap.width + 3 * root.px
                            height: previewVideoWrap.height + 3 * root.px
                            radius: previewVideoWrap.radius + 1.5 * root.px
                            color: "transparent"
                            border.width: 1.5 * root.px
                            border.color: root.isLight ? ink.plateEdge : Qt.rgba(246 / 255, 231 / 255, 216 / 255, 0.30)
                        }
                        Grid {
                            id: previewSpecs
                            objectName: "gamesFacts"
                            readonly property real cellW: (rightMonolith.innerW - 2 * previewSpecs.columnSpacing) / 3
                            x: rightMonolith.pad
                            y: previewVideoWrap.y + previewVideoWrap.height + 14 * root.px
                            width: rightMonolith.innerW
                            columns: 3
                            rowSpacing: 10 * root.px
                            columnSpacing: 10 * root.px
                            component SpecCell: Rectangle {
                                id: sc
                                required property int factIndex
                                required property string lbl
                                required property string val
                                property bool lead: false
                                property bool starred: false
                                property string coreName: ""
                                property bool coreLibretro: false
                                objectName: "gamesFact." + sc.factIndex
                                width: previewSpecs.cellW
                                height: 80 * root.px
                                radius: 14 * root.px
                                color: sc.lead ? Qt.rgba(root.gameSystemGlow.r, root.gameSystemGlow.g, root.gameSystemGlow.b, 0.10) : root.tileFill
                                border.width: 1 * root.px
                                border.color: sc.lead ? Qt.rgba(root.gameSystemGlow.r, root.gameSystemGlow.g, root.gameSystemGlow.b, 0.40) : root.tileEdge
                                Star { visible: sc.starred; unit: root.px; side: 14; x: 16 * root.px; y: 16 * root.px; ink: Tokens.muted }
                                Line { objectName: "gamesFactLabel." + sc.factIndex; unit: root.px; x: 16 * root.px; y: 14 * root.px; width: parent.width - 32 * root.px; elide: Text.ElideRight; text: sc.lbl; color: Tokens.muted; size: 13; weight: Font.Medium }
                                Row {
                                    x: 16 * root.px
                                    y: 40 * root.px
                                    width: parent.width - 32 * root.px
                                    spacing: 6 * root.px
                                    Line {
                                        objectName: "gamesFactValue." + sc.factIndex
                                        unit: root.px
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: Math.min(implicitWidth, parent.width - (valSym.visible ? valSym.width + parent.spacing : 0))
                                        elide: Text.ElideRight
                                        text: sc.val.length > 0 ? sc.val : Words.desktopDash
                                        color: Tokens.textStrong
                                        size: 20
                                        weight: Font.DemiBold
                                    }
                                    CoreSymbol {
                                        id: valSym
                                        objectName: "gamesFactSymbol." + sc.factIndex
                                        anchors.verticalCenter: parent.verticalCenter
                                        name: sc.coreName
                                        libretro: sc.coreLibretro
                                        unit: root.px
                                        side: 18
                                        fallbackInk: Tokens.textStrong
                                        cut: Tokens.surfaceRaised
                                    }
                                }
                            }
                            SpecCell { factIndex: 0; lead: true; lbl: Words.desktopFactCore; val: root.gameEngine.length > 0 ? root.gameEngine : (root.focusedCell ? root.focusedCell.consoleName : ""); coreName: root.gameEngine; coreLibretro: root.gameLibretro }
                            SpecCell { factIndex: 1; lbl: Words.desktopTableColumns[3]; val: root.focusedYear }
                            SpecCell { factIndex: 4; lbl: Words.desktopFactPlayers; val: root.factsHere ? Browse.players : "" }
                            SpecCell { factIndex: 3; readonly property bool timed: root.factsHere && Browse.timePlayed.length > 0; lbl: !timed && root.focusedCell && root.focusedCell.lastPlayedWords.length > 0 ? Words.desktopFactLastPlayed : Words.desktopFactPlayed; val: timed ? Browse.timePlayed : (root.focusedCell ? root.focusedCell.lastPlayedWords : "") }
                            SpecCell { factIndex: 2; lbl: Words.desktopStripStates; val: root.factsHere && Browse.states > 0 ? Words.count(Browse.states) : (root.focusedCell && root.focusedCell.statesCount > 0 ? Words.count(root.focusedCell.statesCount) : Words.count(0)) }
                            SpecCell { factIndex: 5; starred: true; lbl: ""; val: root.focusedCell && root.focusedCell.rating > 0 ? (root.focusedCell.rating * 5).toFixed(1) : "" }
                        }
                        Column {
                            id: aboutCol
                            x: rightMonolith.pad
                            y: previewSpecs.y + previewSpecs.height + 16 * root.px
                            width: rightMonolith.innerW
                            spacing: 12 * root.px
                            Line {
                                id: about
                                objectName: "description"
                                visible: root.factsHere && Browse.description.length > 0
                                unit: root.px
                                width: parent.width
                                text: root.factsHere ? Browse.description : ""
                                wrapMode: Text.WordWrap
                                maximumLineCount: Math.max(3, Math.floor((rightMonolith.height - rightMonolith.pad - aboutCol.y - (chips.implicitHeight > 0 ? chips.implicitHeight + aboutCol.spacing : 0)) / (25 * root.px)))
                                elide: Text.ElideRight
                                color: own.words
                                size: 16
                                lineHeightMode: Text.FixedHeight
                                lineHeight: 25
                            }
                            Flow {
                                id: chips
                                objectName: "gamesChips"
                                width: parent.width
                                spacing: 8 * root.px
                                component FactTag: Rectangle {
                                    id: ftag
                                    required property string tagText
                                    property color bg: Qt.rgba(Tokens.text.r, Tokens.text.g, Tokens.text.b, 0.04)
                                    property color fg: Tokens.text
                                    visible: ftag.tagText.length > 0
                                    height: 30 * root.px
                                    width: visible ? ftagTxt.implicitWidth + 24 * root.px : 0
                                    radius: height / 2
                                    color: ftag.bg
                                    border.width: 1 * root.px
                                    border.color: ink.plateEdge
                                    Line { id: ftagTxt; unit: root.px; anchors.centerIn: parent; text: ftag.tagText; color: ftag.fg; size: 13; weight: Font.Medium }
                                }
                                FactTag { objectName: "genreChip"; tagText: root.factsHere ? Browse.genre : "" }
                                FactTag { objectName: "playersChip"; tagText: root.factsHere ? Browse.players : "" }
                                FactTag { tagText: root.focusedCell && root.focusedCell.patched ? Words.bigPicturePatchedLabel : ""; bg: root.roseBg; fg: ink.rose }
                                FactTag { tagText: root.focusedCell && root.focusedCell.discCount > 1 ? Words.line([Words.count(root.focusedCell.discCount), Words.bigPictureDiscLabel]) : "" }
                            }
                        }
                    }
                    // The empty library's onboarding card.
                    Item {
                        id: emptyOnboarding
                        objectName: "gamesEmptyOnboarding"
                        visible: root.noLibrary
                        x: 0
                        y: 160 * root.px
                        width: root.width
                        height: 900 * root.px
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
                                        onActivated: Actions.openSection(root.settingsKey)
                                        KeyNavigation.up: status.search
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
                                        onActivated: Actions.openSection(root.settingsKey)
                                        KeyNavigation.up: status.search
                                        KeyNavigation.left: onboardFolderBtn
                                    }
                                }
                            }
                        }
                    }
                    Binding {
                        listCells.currentIndex: Browse.focusRow
                    }
                    Item {
                        id: gamesFooter
                        objectName: "gamesFooter"
                        visible: !Browse.typing && !root.noLibrary
                        x: root.leftX
                        y: root.workFoot + 24 * root.px
                        width: root.width - root.leftX - 64 * root.px
                        height: 46 * root.px
                        Rectangle {
                            id: gamesHelp
                            objectName: "gamesHelp"
                            x: 0
                            anchors.verticalCenter: parent.verticalCenter
                            width: gamesHelpRow.implicitWidth + 36 * root.px
                            height: 46 * root.px
                            radius: 23 * root.px
                            color: root.panelFill
                            border.width: 1 * root.px
                            border.color: root.panelBorder
                            Row {
                                id: gamesHelpRow
                                objectName: "help"
                                x: 18 * root.px
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 20 * root.px
                                FooterPrompt {
                                    objectName: "help-PlayResume"
                                    wordsItem.objectName: "helpWords-PlayResume"
                                    unit: root.px
                                    button: PadGlyph.Accept
                                    lead: true
                                    label: root.focusedPaused || (root.focusedCell !== null && root.focusedCell.statesCount > 0) ? Words.desktopResumeLabel : Words.desktopPlayLabel
                                    onTriggered: if (root.focusedCell) Actions.play(root.focusedCell.key)
                                }
                                FooterPrompt {
                                    objectName: "help-Back"
                                    wordsItem.objectName: "helpWords-Back"
                                    unit: root.px
                                    button: PadGlyph.Back
                                    label: Browse.searched && root.backWords.length > 0 ? root.backWords : Words.desktopBackLabel
                                    onTriggered: Actions.back()
                                }
                                FooterPrompt {
                                    objectName: "help-GamePage"
                                    wordsItem.objectName: "helpWords-GamePage"
                                    unit: root.px
                                    button: PadGlyph.Screensaver
                                    label: root.pageWords.length > 0 ? root.pageWords : Words.homeGameDetails
                                    onTriggered: if (root.focusedCell) Actions.openPage(root.focusedCell.key)
                                }
                                FooterPrompt {
                                    objectName: "help-Favourite"
                                    wordsItem.objectName: "helpWords-Favourite"
                                    unit: root.px
                                    button: PadGlyph.Search
                                    label: Words.desktopFavouriteLabel
                                    onTriggered: if (root.focusedCell) Actions.favourite(root.focusedCell.key)
                                }
                                FooterPrompt {
                                    objectName: "help-Places"
                                    wordsItem.objectName: "helpWords-Places"
                                    unit: root.px
                                    button: PadGlyph.Options
                                    label: Words.places.toLowerCase()
                                    capitalization: Font.Capitalize
                                    onTriggered: Actions.openListCard()
                                }
                            }
                        }
                        Rectangle {
                            id: gamesSummaryPill
                            objectName: "gamesSummaryPill"
                            x: parent.width - width
                            anchors.verticalCenter: parent.verticalCenter
                            width: gamesSummaryRow.implicitWidth + 32 * root.px
                            height: 46 * root.px
                            radius: 23 * root.px
                            color: root.panelFill
                            border.width: 1 * root.px
                            border.color: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 0.24)
                            Row {
                                id: gamesSummaryRow
                                anchors.centerIn: parent
                                spacing: 10 * root.px
                                PlanetSphere {
                                    objectName: "gamesFootPlanet"
                                    unit: root.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    planet: -2
                                    engine: root.inConsole ? root.sectionEngine : root.gameEngine
                                    libretro: root.inConsole ? root.sectionLibretro : root.gameLibretro
                                    side: 20
                                    glowBlur: 8
                                    glowSpread: 1
                                    pixelScale: canvas.unit
                                }
                                Line {
                                    objectName: "gamesFootSummary"
                                    unit: root.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: Words.line([Browse.heading, Browse.countLine])
                                    color: Tokens.muted
                                    size: 14.5
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
