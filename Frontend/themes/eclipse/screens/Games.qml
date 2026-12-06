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
        root.noLibrary ? onboardFolderBtn : (leftPane.listCellsItem.count > 0 ? leftPane.listCellsItem : leftPane.emptyFilterBtnItem)
    ]
    // The preview stage the host draws its trusted clip over, in the screen's own pixels.
    readonly property string previewClipSource: root.focusedCell ? root.focusedCell.video : ""
    readonly property string previewStillSource: root.focusedArt
    readonly property bool previewMuted: root.previewMuted
    readonly property bool previewClipActive: !root.noLibrary && rightMonolith.visible && screen.previewClipSource.length > 0
    readonly property point previewStageAt: screen.width > 0 && rightMonolith.x >= 0 && rightMonolith.y >= 0 && rightMonolith.previewStageItem.width > 0 && canvas.unit > 0 ? rightMonolith.previewStageItem.mapToItem(screen, 0, 0) : Qt.point(0, 0)
    readonly property real previewStageX: screen.previewStageAt.x
    readonly property real previewStageY: screen.previewStageAt.y
    readonly property real previewStageW: rightMonolith.previewStageItem.width * canvas.unit
    readonly property real previewStageH: rightMonolith.previewStageItem.height * canvas.unit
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
            readonly property color sectionSystemGlow: leftPane.sectionSphereItem.resolvedPlanet >= 0 ? leftPane.sectionSphereItem.tint : (root.sectionGlow.length > 0 ? root.sectionGlow : Tokens.coronaColor)
            readonly property color gameSystemGlow: coverCard.coverSphereItem.resolvedPlanet >= 0 ? coverCard.coverSphereItem.tint : (root.gameGlow.length > 0 ? root.gameGlow : Tokens.coronaColor)
            // Inside a console its glow; in a place of every console, the focused game's console's.
            readonly property color systemGlow: root.inConsole ? root.sectionSystemGlow : root.gameSystemGlow
            // A core chip's words: the planet's light in the dark, else the glow lifted toward white.
            readonly property color sectionCoreInk: root.isLight ? Tokens.text : (leftPane.sectionSphereItem.resolvedPlanet >= 0 ? leftPane.sectionSphereItem.tintLight : Qt.tint(root.sectionSystemGlow, "#99FFFFFF"))
            readonly property color gameCoreInk: root.isLight ? Tokens.text : (coverCard.coverSphereItem.resolvedPlanet >= 0 ? coverCard.coverSphereItem.tintLight : Qt.tint(root.gameSystemGlow, "#99FFFFFF"))
            readonly property color coronaInk: root.isLight ? Tokens.textStrong : Tokens.coronaColor
            property string settingsKey
            property string backWords
            property string pageWords
            property string letterWords
            readonly property bool noLibrary: Library.consoles.count === 0 && leftPane.listCellsItem.count === 0 && !Browse.searched
            readonly property var focusedCell: leftPane.listCellsItem.currentItem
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
                        below: root.noLibrary ? onboardFolderBtn : leftPane.filterCyclePillItem
                    }
                    // Left sidebar: crumb and console stepper, console identity, A-Z rail and the game list.
                    GamesSidebar {
                        id: leftPane
                        visible: !root.noLibrary
                        x: 0
                        y: 0
                        width: root.leftX + root.leftW
                        height: root.workFoot
                        unit: root.px
                        pixelScale: canvas.unit
                        controller: frame.controller
                        noLibrary: root.noLibrary
                        isLight: root.isLight
                        inConsole: root.inConsole
                        sectionEngine: root.sectionEngine
                        sectionLibretro: root.sectionLibretro
                        sectionSystemGlow: root.sectionSystemGlow
                        sectionCoreInk: root.sectionCoreInk
                        systemGlow: root.systemGlow
                        coronaInk: root.coronaInk
                        letterWords: root.letterWords
                        leftX: root.leftX
                        leftW: root.leftW
                        workTop: root.workTop
                        workFoot: root.workFoot
                        railW: root.railW
                        listX: root.listX
                        listW: root.listW
                        rowH: root.rowH
                        rowGap: root.rowGap
                        counterH: root.counterH
                        rowsShown: root.rowsShown
                        rowsHeight: root.rowsHeight
                        reach: root.reach
                        searchItem: status.search
                        favBtnItem: coverCard.favBtnItem
                    }
                    // Centre column: the focused game's cover at its own shape, anchored to the monolith's foot.
                    GamesCoverMonolith {
                        id: coverCard
                        visible: !root.noLibrary && root.focusedCell !== null
                        width: Math.max(230 * root.px, root.artW)
                        height: root.artH + root.coverChromeH
                        x: root.stageX + (root.colW - width) / 2
                        y: rightMonolith.y + rightMonolith.height - height
                        unit: root.px
                        pixelScale: canvas.unit
                        controller: frame.controller
                        isLight: root.isLight
                        focusedCell: root.focusedCell
                        focusedYear: root.focusedYear
                        focusedPaused: root.focusedPaused
                        gameEngine: root.gameEngine
                        gameLibretro: root.gameLibretro
                        systemGlow: root.systemGlow
                        gameSystemGlow: root.gameSystemGlow
                        gameCoreInk: root.gameCoreInk
                        coronaInk: root.coronaInk
                        successInk: root.successInk
                        roseBg: root.roseBg
                        pane: root.pane
                        artW: root.artW
                        artH: root.artH
                        coverHeadH: root.coverHeadH
                        coverFootH: root.coverFootH
                        listCellsItem: leftPane.listCellsItem.count > 0 ? leftPane.listCellsItem : null
                        searchItem: status.search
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
                    GamesAsideMonolith {
                        id: rightMonolith
                        visible: !root.noLibrary && root.focusedCell !== null
                        x: root.asideX
                        y: root.asideY
                        width: root.asideW
                        height: root.asideH
                        unit: root.px
                        pixelScale: canvas.unit
                        isLight: root.isLight
                        focusedCell: root.focusedCell
                        factsHere: root.factsHere
                        focusedYear: root.focusedYear
                        focusedArt: root.focusedArt
                        mediaAt: root.mediaAt
                        previewMuted: root.previewMuted
                        gameEngine: root.gameEngine
                        gameLibretro: root.gameLibretro
                        systemGlow: root.systemGlow
                        gameSystemGlow: root.gameSystemGlow
                        successInk: root.successInk
                        roseBg: root.roseBg
                        glassTop: root.glassTop
                        glassFoot: root.glassFoot
                        glassEdge: root.glassEdge
                        tileFill: root.tileFill
                        tileEdge: root.tileEdge
                        onToggleMuteRequested: root.previewMuted = !root.previewMuted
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
                        target: leftPane.listCellsItem
                        property: "currentIndex"
                        value: Browse.focusRow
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
