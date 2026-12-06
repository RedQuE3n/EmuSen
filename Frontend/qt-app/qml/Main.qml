pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.Endymion
import QtQuick.Controls
import EmuSen.Play as Play
import EmuSen.App
import EmuSen.Esde as Esde

// emusen-qt's window: top-level orchestrator for game playback, themes, settings, tools, notices, and splash.
Window {
    id: program
    objectName: "program"
    visible: false
    property int windowedWidth: 0
    property int windowedHeight: 0
    property int savedWindowWidth: 0
    property int savedWindowHeight: 0
    property bool windowResizable: true
    color: Kit.Tokens.voidFill
    property string platformLibrary
    property double feed: 0
    property bool splash: true
    property bool launchMarquee: program.splash
    property bool reducedMotion: false
    property bool gameMode: false
    property bool guideChords: false
    property bool fullScreenAsked: false
    property bool bigScreen: true
    // Track full-screen geometry outside nested Game Mode so Gamescope keeps compositor dimensions.
    Binding { target: program; property: "width"; value: program.screen.width; when: program.fullScreenAsked && !program.gameMode && program.screen !== null; restoreMode: Binding.RestoreNone }
    Binding { target: program; property: "height"; value: program.screen.height; when: program.fullScreenAsked && !program.gameMode && program.screen !== null; restoreMode: Binding.RestoreNone }
    readonly property bool windowedSizeRead: program.windowedWidth > 0 && program.windowedHeight > 0
    CompositorAnswer {
        id: compositorAnswer
        objectName: "compositorAnswer"
        window: program
        onFullScreenChanged: {
            if (!compositorAnswer.fullScreen && !program.fullScreenAsked) {
                if (program.windowedSizeRead) {
                    program.width = program.windowedWidth
                    program.height = program.windowedHeight
                } else if (program.savedWindowWidth > 0 && program.savedWindowHeight > 0) {
                    program.width = program.savedWindowWidth
                    program.height = program.savedWindowHeight
                }
                program.requestUpdate()
            }
        }
    }
    signal applyFullScreenToggle()
    onApplyFullScreenToggle: {
        if (program.visibility !== Window.FullScreen && !program.windowedSizeRead && program.width > 0 && program.height > 0) {
            program.savedWindowWidth = program.width
            program.savedWindowHeight = program.height
        }
        program.fullScreenAsked = program.visibility !== Window.FullScreen
        program.visibility = program.fullScreenAsked ? Window.FullScreen : Window.Windowed
        if (!program.fullScreenAsked) {
            if (program.windowedSizeRead) {
                program.width = program.windowedWidth
                program.height = program.windowedHeight
            } else if (program.savedWindowWidth > 0 && program.savedWindowHeight > 0) {
                program.width = program.savedWindowWidth
                program.height = program.savedWindowHeight
            }
        }
        program.requestUpdate()
    }
    // WindowResizable off holds the window at the setting's size by pinning minimum and maximum dimensions.
    Binding { target: program; property: "minimumWidth"; value: program.windowedWidth; when: !program.fullScreenAsked && !program.windowResizable && program.windowedSizeRead }
    Binding { target: program; property: "maximumWidth"; value: program.windowedWidth; when: !program.fullScreenAsked && !program.windowResizable && program.windowedSizeRead }
    Binding { target: program; property: "minimumHeight"; value: program.windowedHeight; when: !program.fullScreenAsked && !program.windowResizable && program.windowedSizeRead }
    Binding { target: program; property: "maximumHeight"; value: program.windowedHeight; when: !program.fullScreenAsked && !program.windowResizable && program.windowedSizeRead }
    property string theme
    property list<string> coverStores
    property string onlyPads
    property string coresWorld
    property string scraperTest
    property string cheatsUrl
    property string themesCatalogUrl
    readonly property bool reading: library.loading || !settingsLayer.settingsModel.ready || !pads.answered
    readonly property bool splashShown: program.splash && (program.led ? !themeSplash.done : (!moonrise.done || moonrise.opacity > 0))
    readonly property bool themeLeads: program.themeHost?.leads ?? false
    property bool led: false
    onThemeLeadsChanged: if (program.themeLeads) program.led = true
    readonly property bool moonriseHeld: program.led || (themeEsdeLayer.chosenTheme.active && (program.themeHost === null || !(program.themeHost.host.ready || program.themeHost.failed) || program.themeHost.splashComing))
    readonly property int padFamily: {
        const family = settingsLayer.settingsModel.controllerFamily >= 0 ? settingsLayer.settingsModel.controllerFamily : pads.family
        return family === Kit.Families.Generic ? Kit.Families.Xbox : family
    }
    readonly property bool gameShown: screens.shown === Screens.Game
    readonly property bool pauseShown: screens.shown === Screens.Pause
    property bool debugOpen: false
    readonly property bool bigDebugShown: program.bigScreen && (program.debugOpen || screens.shown === Screens.Debug)
    readonly property bool debugShortcutReady: !program.splashShown && !launch.asking && !launch.marqueeShown && !screensLayer.resumeDialog.sheetOpen && !player.session.resumeAsked && !settingsLayer.settingsModel.typing && !settingsLayer.settingsModel.listening && !settingsLayer.settingsModel.listeningPad && !settingsLayer.settingsModel.bindingsShown && !settingsLayer.settingsModel.shadersShown && !settingsLayer.settingsModel.savesShown && !program.rewindOverlayOpen && !program.cheatSearchOpen && !coreSettingsModel.open && !desktopLayer.debugWorkbench.cliTyping && !desktopLayer.debugWorkbench.hexPadOpen
    property bool rewindOverlayOpen: false
    property bool cheatSearchOpen: false
    property bool closingFromOverlay: false
    signal toggleDebugRequested()
    onToggleDebugRequested: {
        if (program.bigScreen) {
            if (program.bigDebugShown) {
                program.debugOpen = false
                if (screens.shown === Screens.Debug)
                    screens.back()
            } else {
                program.debugOpen = true
            }
            program.settleFocus()
        } else if (desktopLayer.desktopModel.gameShown) {
            if (program.themeHost?.desktopPlaying ?? false) {
                player.session.pause()
                desktopLayer.desktopModel.openDebug()
                screens.library()
            } else {
                desktopLayer.desktopModel.debugDocked = !desktopLayer.desktopModel.debugDocked
            }
            program.settleFocus()
        } else {
            if (desktopLayer.desktopModel.view === 3)
                desktopLayer.desktopModel.closeDebug()
            else
                desktopLayer.desktopModel.openDebug()
            program.settleFocus()
        }
    }
    onPauseShownChanged: {
        if (program.pauseShown) {
            program.closingFromOverlay = false
        } else {
            if (program.rewindOverlayOpen || program.cheatSearchOpen) program.closingFromOverlay = true
            screensLayer.pauseScreen.pauseModel.closeRewindWindow()
            program.rewindOverlayOpen = false
            program.cheatSearchOpen = false
            screensLayer.cheatSearchModel.close()
            if (coreSettingsModel.open && coreSettingsModel.live)
                coreSettingsModel.close()
        }
    }
    readonly property bool desktopOverlayShown: !program.bigScreen && (screens.shown === Screens.Page || screens.shown === Screens.Tool || screens.shown === Screens.Cores || screens.shown === Screens.Themes)
    readonly property ThemeHost themeHost: themeEsdeLayer.chosenTheme.item as ThemeHost
    property string themeWords
    property bool esdeChosen: false
    property bool navigationSounds: true
    property bool splashMoonrise: false
    property bool fetchPacks: false
    readonly property Esde.View esdeView: themeEsdeLayer.esdeLoader.item as Esde.View
    readonly property bool esdeWanted: program.esdeChosen || library.themed
    readonly property bool esdeFailed: (program.esdeView?.scene.problem.length ?? 0) > 0 || ((program.esdeView?.scene.revision ?? 0) > 0 && !(program.esdeView?.scene.themed ?? false))
    readonly property bool esdeLook: program.esdeWanted && !program.esdeFailed
    readonly property bool lookSettled: !program.esdeWanted || program.esdeFailed || (program.esdeView?.scene.themed ?? false)
    property string inHand
    signal play(string path)
    onPlay: (path) => {
        player.session.forceFresh = false
        player.session.startState = ""
        launch.prepare(path)
    }
    signal playFresh(string path)
    onPlayFresh: (path) => {
        if (player.session.running && player.game === path)
            player.session.close()
        player.session.forceFresh = true
        player.session.startState = ""
        launch.prepare(path)
    }
    signal playFrom(string path, string state)
    onPlayFrom: (path, state) => {
        player.session.forceFresh = false
        player.session.startState = state
        launch.prepare(path)
    }
    signal said(string words, bool attention, bool overGame)
    onSaid: (words, attention, overGame) => { if (words.length > 0) notices.raise(words, attention, overGame) }
    signal handoffGame(string path)
    onHandoffGame: (path) => {
        if (program.feed === 0)
            library.started(path)
        if (player.session.running && player.game !== path)
            player.session.close()
        screens.play()
        player.game = path
        player.session.resume()
    }
    signal startConsoleFlow(string key)
    onStartConsoleFlow: (key) => {
        if (screens.eclipse && program.bigScreen && program.launchMarquee && launch.marqueeDurationMs > 0) {
            const meta = settingsLayer.settingsModel.marqueeMetaFor(key)
            launch.beginMarquee(key, meta.biosTitle ?? key, meta.system ?? key, meta.planet ?? 0, meta.core ?? "", meta.face ?? "", meta.shader ?? "", meta.biosSlot ?? "", "", "", true)
            return
        }
        player.session.openConsole(key)
    }
    signal settleFocus()
    onSettleFocus: {
        if (program.splashShown || player.session.resumeAsked || screensLayer.resumeDialog.sheetOpen || launch.asking || launch.marqueeShown)
            return
        if (!program.bigScreen) {
            if (settingsLayer.settingsEclipseBindings.focus)
                settingsLayer.settingsEclipseBindings.forceActiveFocus()
            else if (settingsLayer.settingsEclipseShaders.focus)
                settingsLayer.settingsEclipseShaders.forceActiveFocus()
            else if (settingsLayer.settingsEclipseSaves.focus)
                settingsLayer.settingsEclipseSaves.forceActiveFocus()
            else if (settingsLayer.settingsThemeTypingScope.active && settingsLayer.settingsThemeTypingScope.focus)
                settingsLayer.settingsThemeTypingScope.forceActiveFocus()
            else if (settingsLayer.settingsThemeListener.focus)
                settingsLayer.settingsThemeListener.forceActiveFocus()
            else if (screensLayer.themesLoader.active && screensLayer.themesLoader.focus)
                screensLayer.themesLoader.forceActiveFocus()
            else if (screensLayer.coresLoader.active && screensLayer.coresLoader.focus)
                screensLayer.coresLoader.forceActiveFocus()
            else if (screensLayer.jobsLoader.active && screensLayer.jobsLoader.focus)
                screensLayer.jobsLoader.forceActiveFocus()
            else if (screensLayer.pageScreen.visible && screens.shown === Screens.Page)
                screensLayer.pageScreen.focusActive()
            else if (themeEsdeLayer.chosenTheme.active && themeEsdeLayer.chosenTheme.focus)
                themeEsdeLayer.chosenTheme.forceActiveFocus()
            else if (desktopLayer.desktopShell.focus)
                desktopLayer.desktopShell.forceActiveFocus()
            else if (player.focus)
                player.forceActiveFocus()
            else
                shell.forceActiveFocus()
        } else if (settingsLayer.settingsThemeTypingScope.active && settingsLayer.settingsThemeTypingScope.focus) {
            settingsLayer.settingsThemeTypingScope.forceActiveFocus()
        } else if (coreSettingsLoader.active && coreSettingsLoader.focus) {
            coreSettingsLoader.forceActiveFocus()
        } else if (debugLoader.active && debugLoader.focus) {
            debugLoader.forceActiveFocus()
        } else if (player.focus) {
            player.forceActiveFocus()
        } else if (settingsLayer.settingsEclipseBindings.focus) {
            settingsLayer.settingsEclipseBindings.forceActiveFocus()
        } else if (settingsLayer.settingsEclipseShaders.focus) {
            settingsLayer.settingsEclipseShaders.forceActiveFocus()
        } else if (settingsLayer.settingsEclipseSaves.focus) {
            settingsLayer.settingsEclipseSaves.forceActiveFocus()
        } else if (screensLayer.rewindWindowLoader.active && screensLayer.rewindWindowLoader.focus) {
            screensLayer.rewindWindowLoader.forceActiveFocus()
        } else if (screensLayer.cheatSearchLoader.active && screensLayer.cheatSearchLoader.focus) {
            screensLayer.cheatSearchLoader.forceActiveFocus()
        } else if (screensLayer.pauseScreen.visible && program.pauseShown) {
            screensLayer.pauseScreen.focusActive()
        } else if (screensLayer.homeCardScreen.visible && screens.shown === Screens.HomeCard) {
            screensLayer.homeCardScreen.focusActive()
        } else if (screensLayer.pageScreen.visible && screens.shown === Screens.Page && !(program.themeHost?.pageDrawn ?? false)) {
            screensLayer.pageScreen.focusActive()
        } else if (screensLayer.collectionsEclipse.visible) {
            screensLayer.collectionsEclipse.focusActive()
        } else if (screensLayer.toolsEclipse.visible) {
            screensLayer.toolsEclipse.focusActive()
        } else if (themeEsdeLayer.chosenTheme.active && themeEsdeLayer.chosenTheme.focus) {
            themeEsdeLayer.chosenTheme.forceActiveFocus()
        } else if (themeEsdeLayer.esdeLoader.focus) {
            themeEsdeLayer.esdeLoader.forceActiveFocus()
        } else if (settingsLayer.settingsSlot.focus) {
            settingsLayer.settingsSlot.forceActiveFocus()
        } else if (screensLayer.themesLoader.focus) {
            screensLayer.themesLoader.forceActiveFocus()
        } else if (screensLayer.coresLoader.focus) {
            screensLayer.coresLoader.forceActiveFocus()
        } else if (screensLayer.jobsLoader.focus) {
            screensLayer.jobsLoader.forceActiveFocus()
        } else if (referenceHost.takesFocus) {
            referenceHost.focusActiveSlot()
        } else if (!shell.activeFocus && (!program.activeFocusItem || program.activeFocusItem === program.contentItem)) {
            shell.forceActiveFocus()
        }
    }
    onBigScreenChanged: program.settleFocus()
    signal saidFolder(string words, string folder, bool attention, bool overGame)
    onSaidFolder: (words, folder, attention, overGame) => {
        noticePresenter.setPendingFolder(words, folder)
        if (words.length > 0) notices.raise(words, attention, overGame)
    }
    // Single root item catching unhandled keys as global away-from-game hotkeys.
    Item {
        id: shell
        objectName: "shell"
        anchors.fill: parent
        Keys.onPressed: (event) => event.accepted = (!program.gameShown || (!program.bigScreen && !player.activeFocus)) && player.session.awayKey(event.key, event.modifiers, true, event.isAutoRepeat, !program.pauseShown && !desktopLayer.desktopModel.gameShown)
        Keys.onReleased: (event) => event.accepted = (!program.gameShown || (!program.bigScreen && !player.activeFocus)) && player.session.awayKey(event.key, event.modifiers, false, event.isAutoRepeat, !program.pauseShown && !desktopLayer.desktopModel.gameShown)

        LaunchModel {
            id: launch
            objectName: "launch"
            platformLibrary: program.platformLibrary
            cores: library.cores
            onReady: (path) => {
                if (screens.eclipse && program.bigScreen && program.launchMarquee && launch.marqueeDurationMs > 0) {
                    const consoleKey = library.consoleOf(path)
                    const meta = settingsLayer.settingsModel.marqueeMetaFor(consoleKey)
                    const title = library.titleOf(path)
                    const cover = library.coverOf(path)
                    const slot = player.session.startState.length > 0 ? (meta.slotResume ?? "") : (player.session.forceFresh ? (meta.slotFresh ?? "") : (meta.slotAuto ?? ""))
                    launch.beginMarquee(path, title.length > 0 ? title : path, meta.system ?? consoleKey, meta.planet ?? 0, meta.core ?? "", meta.face ?? "", meta.shader ?? "", slot, cover, "", false)
                    return
                }
                program.handoffGame(path)
            }
            onHandoff: (target, emptyBios) => {
                if (emptyBios) player.session.openConsole(target)
                else program.handoffGame(target)
            }
            onDropped: {
                player.session.startState = ""
                program.settleFocus()
            }
            onNoticeChanged: program.said(launch.notice, launch.noticeAttention, true)
        }
        Screens {
            id: screens
            objectName: "screens"
            libraryModel: library
            settingsModel: settingsLayer.settingsModel
            gameRunning: player.session.running
            lastPlayed: library.lastPlayed
            inHand: program.inHand
            pauseGame: player.session.game
            found: games.count > 0
            themed: program.esdeLook
            bigScreen: program.bigScreen
            onQuit: power.finishQuit(player.session.saveForPower(true))
            onPowerAsked: (key) => power.trigger(key, player.session.running)
            onResumed: player.session.resume()
            onConsoleStarted: (key) => program.startConsoleFlow(key)
            onGridEnteredFresh: games.resetFocus()
        }
        PowerModel {
            id: power
            objectName: "power"
            onSaveNeeded: (closeSession) => power.saved(player.session.saveForPower(closeSession))
            onMinimizeAsked: program.showMinimized()
            onQuitAsked: Qt.quit()
            onProblemChanged: program.said(power.problem, true, false)
        }
        Binding { target: Kit.Tokens; property: "reducedMotion"; value: settingsLayer.settingsModel.ready ? settingsLayer.settingsModel.reducedMotion : program.reducedMotion }
        Binding { target: Kit.Tokens; property: "textSize"; value: settingsLayer.settingsModel.textSize }
        Binding { target: Kit.Tokens; property: "variant"; value: settingsLayer.settingsModel.light ? Kit.Variants.Light : Kit.Variants.Dark; when: settingsLayer.settingsModel.ready }
        Binding { target: Kit.Tokens; property: "tone"; value: settingsLayer.settingsModel.appearanceTone; when: settingsLayer.settingsModel.ready }
        Binding { target: Kit.Tokens; property: "form"; value: program.bigScreen ? Kit.Forms.BigScreen : Kit.Forms.Desktop }
        LibraryModel {
            id: library
            objectName: "library"
            platformLibrary: program.platformLibrary
            fetchPacks: program.fetchPacks
            byFacts: games.byFacts || themeEsdeLayer.chosenTheme.active || (!program.bigScreen && desktopLayer.desktopShell.active)
        }
        PadReader {
            id: pads
            objectName: "pads"
            platformLibrary: program.platformLibrary
            onlyPads: program.onlyPads
            gameMuted: Kit.PadRouter.guideHeld
            // Route pad input to active theme, reference host, or program router while releasing across all routers.
            onButton: (button, down) => {
                if (!down) {
                    program.themeHost?.feed.push(button, false)
                    referenceHost.feed.push(button, false)
                    Kit.PadRouter.push(button, false)
                }
                settingsLayer.settingsModel.listeningPad ? undefined : settingsLayer.settingsModel.testing ? (settingsLayer.settingsModel.testerButton(button, down, Kit.PadRouter.swapAcceptBack) ? Kit.PadRouter.push(button, down) : undefined) : (launch.marqueeShown || settingsLayer.settingsModel.savesShown || coreSettingsModel.open) ? Kit.PadRouter.push(button, down) : (!(settingsLayer.settingsModel.typing || screens.shown === Screens.Search) && down && noticePresenter.takePad(button)) ? undefined : program.themeHost?.holdsFocus ? program.themeHost.feed.push(button, down) : referenceHost.holdsFocus ? referenceHost.feed.push(button, down) : Kit.PadRouter.push(button, down)
            }
            onSeatsChanged: settingsLayer.settingsModel.seatsChanged()
            onNotice: (words) => {
                if (settingsLayer.settingsModel.controllerNotices)
                    program.said(words, false, true)
            }
        }
        Binding { target: Kit.PadRouter; property: "swapAcceptBack"; value: settingsLayer.settingsModel.swapButtons; when: settingsLayer.settingsModel.ready }
        Binding { target: player.session; property: "rumble"; value: settingsLayer.settingsModel.rumble; when: settingsLayer.settingsModel.ready }
        Binding { target: player.session; property: "volume"; value: settingsLayer.settingsModel.volume; when: settingsLayer.settingsModel.ready }
        Binding { target: player.session; property: "output"; value: settingsLayer.settingsModel.output; when: settingsLayer.settingsModel.ready }
        Binding { target: player.session; property: "syncToDisplay"; value: settingsLayer.settingsModel.syncToDisplay; when: settingsLayer.settingsModel.ready }
        Binding { target: player.session; property: "pauseInBackground"; value: settingsLayer.settingsModel.pauseInBackground; when: settingsLayer.settingsModel.ready }
        Clock {
            id: clock
            objectName: "clock"
            controllers: pads.connected
            console: player.session.running ? library.consoleOf(player.session.game) : ""
            gamePaused: player.session.running && player.session.paused
        }
        Timer {
            interval: 15000
            repeat: true
            running: true
            onTriggered: clock.tick()
        }
        Battery {
            id: machineBattery
            objectName: "battery"
            platformLibrary: program.platformLibrary
            onPlatformLibraryChanged: machineBattery.read()
        }
        Timer {
            interval: machineBattery.every
            repeat: true
            running: true
            triggeredOnStart: true
            onTriggered: machineBattery.read()
        }
        Play.Game {
            id: player
            objectName: "game"
            anchors.fill: parent
            visible: program.gameShown || program.pauseShown || (program.bigScreen && screens.shown === Screens.Home && player.session.running)
            inFront: program.gameShown && !player.session.resumeAsked && !screensLayer.resumeDialog.sheetOpen
            gameMode: program.gameMode
            guideChords: settingsLayer.settingsModel.ready ? settingsLayer.settingsModel.guideChords : program.guideChords
            showStatusText: settingsLayer.settingsModel.showStatusText
            showFps: settingsLayer.settingsModel.showFps
            showStatusBar: settingsLayer.settingsModel.showStatusBar
            focus: (program.gameShown || (!program.bigScreen && program.pauseShown)) && !player.session.resumeAsked && !screensLayer.resumeDialog.sheetOpen && !program.desktopOverlayShown && !program.bigDebugShown && (program.bigScreen || (!desktopLayer.desktopModel.drawerOpen && !desktopLayer.desktopModel.debugDocked))
            onFocusChanged: program.settleFocus()
            feed: program.feed
            platformLibrary: program.platformLibrary
            cores: library.cores
            pads: pads.gamePads
            onMenu: {
                if (!player.session.running && !(program.feed === 0 && player.game.length > 0))
                    return
                if (program.bigScreen) {
                    player.session.pause()
                    screens.menu()
                } else {
                    player.session.pause()
                    desktopLayer.desktopModel.drawerOpen = !desktopLayer.desktopModel.drawerOpen
                }
            }
            onExitAsked: {
                player.session.pause()
                screens.library()
            }
            onBigScreenAsked: program.bigScreen = !program.bigScreen
            onFullScreenAsked: program.applyFullScreenToggle()
        }
        GameModel {
            id: games
            objectName: "gridGames"
            games: (library.loading && library.revision === 0) || library.revision < 0 ? "" : library.gamesOf(screens.key)
            section: screens.key
            sectionName: library.headingOf(screens.key)
            favouritesFirst: library.favouritesFirst
            startable: library.startable
            collections: library.collections
            onPassedBack: screens.back()
        }
        // Reference theme drawing every role the chosen theme does not provide.
        ThemeHost {
            id: referenceHost
            objectName: "reference"
            anchors.fill: parent
            visible: program.bigScreen && !program.gameShown && !program.bigDebugShown
            folder: (!program.esdeLook && !(themeEsdeLayer.chosenTheme.active && (!program.themeHost || (!program.themeHost.host.ready && !program.themeHost.failed) || ((program.themeHost.home ?? false) && (program.themeHost.consoles ?? false) && (program.themeHost.games ?? false))))) ? BuiltInThemes.reference : ""
            coverStores: program.coverStores
            screens: screens
            library: library
            session: player.session
            clock: clock
            battery: machineBattery.level
            charging: machineBattery.charging
            grid: games
            picture: player.picture
            controllers: pads.connected
            family: program.padFamily
            reducedMotion: program.reducedMotion
            swap: Kit.PadRouter.swapAcceptBack
            inputs: !program.splashShown
            bigScreen: program.bigScreen
            homeWanted: !program.esdeLook && !(program.themeHost?.home ?? false)
            consolesWanted: !program.esdeLook && !(program.themeHost?.consoles ?? false)
            gamesWanted: !program.esdeLook && !(program.themeHost?.games ?? false)
            desktopLibraryWanted: false
            desktopTableWanted: false
            desktopPlayingWanted: false
            desktopSettingsWanted: false
            onPlayed: (path) => program.play(path)
            onFavourite: (path) => library.toggleFavourite(path)
            onResumed: screens.resume()
            onBacked: screens.shown === Screens.Consoles ? screens.back() : games.back()
            onFocused: (game) => {
                program.inHand = game
                if (screens.shown !== Screens.Home && games.rowOf(game) >= 0)
                    games.focused = games.rowOf(game)
            }
        }
        MainDesktopLayer {
            id: desktopLayer
            program: program
            screens: screens
            library: library
            session: player.session
            settingsModel: settingsLayer.settingsModel
            clock: clock
            machineBattery: machineBattery
            pads: pads
            folders: settingsLayer.folders
        }
        Loader {
            id: debugLoader
            objectName: "debugLoader"
            anchors.fill: parent
            z: 1
            active: program.bigDebugShown && !program.splashShown
            visible: active
            focus: active
            onFocusChanged: program.settleFocus()
            onLoaded: program.settleFocus()
            onActiveChanged: if (!active) program.settleFocus()
            sourceComponent: DebugEclipse {
                debugModel: desktopLayer.debugWorkbench
                telemetry: desktopLayer.sysTelemetry
                clock: clock
                battery: machineBattery.level
                padFamily: program.padFamily
                splashShown: program.splashShown
                bigScreen: program.bigScreen
                onBackRequested: {
                    program.debugOpen = false
                    if (screens.shown === Screens.Debug)
                        screens.back()
                    program.settleFocus()
                }
            }
        }
        CoreSettingsModel {
            id: coreSettingsModel
            objectName: "coreSettingsModel"
            platformLibrary: program.platformLibrary
            cores: library.cores
            world: screens.shown === Screens.Settings ? settingsLayer.settingsModel.world : program.coresWorld
            session: player.session
            onClosed: (caller) => program.settleFocus()
        }
        Loader {
            id: coreSettingsLoader
            objectName: "coreSettingsLoader"
            anchors.fill: parent
            z: 2
            active: program.bigScreen && coreSettingsModel.open && !program.splashShown
            visible: active
            focus: active
            onFocusChanged: program.settleFocus()
            onLoaded: program.settleFocus()
            onActiveChanged: if (!active) program.settleFocus()
            sourceComponent: FocusScope {
                CoreSettingsEclipse {
                    focus: true
                    coreSettings: coreSettingsModel
                    padFamily: program.padFamily
                    battery: machineBattery.level
                    clockText: clock.shortTime
                    splashShown: program.splashShown
                }
            }
        }
        MainThemeEsdeLayer {
            id: themeEsdeLayer
            program: program
            screens: screens
            library: library
            player: player
            games: games
            clock: clock
            machineBattery: machineBattery
            pads: pads
            launch: launch
            referenceHost: referenceHost
            settingsModel: settingsLayer.settingsModel
            coreSettingsModel: coreSettingsModel
            pageScreen: screensLayer.pageScreen
            desktopModel: desktopLayer.desktopModel
            desktopThemesModel: desktopLayer.desktopThemesModel
            desktopToolsModel: desktopLayer.desktopToolsModel
            desktopCollectionsModel: desktopLayer.desktopCollectionsModel
            splashLayer: splashLayer
            themeSplash: themeSplash
            notices: notices
        }
        MainSettingsLayer {
            id: settingsLayer
            program: program
            screens: screens
            library: library
            session: player.session
            pads: pads
            clock: clock
            machineBattery: machineBattery
            desktopModel: desktopLayer.desktopModel
            coreSettingsModel: coreSettingsModel
        }
        MainScreensLayer {
            id: screensLayer
            program: program
            screens: screens
            library: library
            player: player
            clock: clock
            machineBattery: machineBattery
            launch: launch
            settingsModel: settingsLayer.settingsModel
            coreSettingsModel: coreSettingsModel
            folders: settingsLayer.folders
        }
        Kit.NoticeModel {
            id: notices
            objectName: "notices"
            gameRunning: program.gameShown
        }
        NoticePresenter {
            id: noticePresenter
            objectName: "noticePresenter"
            active: Kit.Tokens.coronaRim > 0 && notices.shown
            onActionTriggered: (path) => settingsLayer.folders.open(path)
        }
        Timer {
            interval: Kit.Tokens.fade
            running: !program.splashShown && program.themeWords.length > 0
            onTriggered: program.said(program.themeWords, true, false)
        }
        Connections {
            target: player.session
            function onNoticeChanged() { program.said(player.session.notice, player.session.noticeAttention, true) }
            function onGameAsked() { screens.resume() }
            function onPlayed(path, seconds) { library.played(path, seconds, settingsLayer.settingsModel.playHours) }
            function onStartedPlaying(path) { library.started(path) }
        }
        Connections {
            target: player.session
            function onStartedPlaying() { screens.markPlaying() }
            function onResumeAskedChanged() { program.settleFocus() }
        }
        Connections {
            target: player.session
            function onProblemChanged() { program.saidFolder(player.session.problem, player.session.failedFolder, true, true) }
            function onOpenFailed() { screens.failed() }
        }
        Connections {
            target: library
            function onProblemChanged() { program.said(library.problem, true, false) }
        }
        Connections {
            target: settingsLayer.settingsModel
            function onProblemChanged() { program.said(settingsLayer.settingsModel.problem, true, false) }
            function onTestCueAsked(notice) { program.said(notice, false, false) }
        }
        Connections {
            target: settingsLayer.settingsModel
            enabled: themeEsdeLayer.cues.on
            function onTestCueAsked() { themeEsdeLayer.cues.launch() }
        }
        Connections {
            target: pads
            function onProblemChanged() { program.said(pads.problem, true, false) }
        }
        NoticeScreen {
            notices: notices
            presenter: noticePresenter
            padFamily: program.padFamily
        }
        Kit.Moonrise {
            id: moonrise
            objectName: "moonrise"
            readonly property bool done: moonrise.finished && !library.loading && program.lookSettled
            anchors.fill: parent
            visible: program.splash && moonrise.opacity > 0 && !program.moonriseHeld
            opacity: moonrise.done ? 0 : 1
            running: program.splash && !program.led
            focus: program.splashShown && !program.led
            title: Words.title
            caption: library.splashCaption
            worlds: library.splashWorlds
            Behavior on opacity {
                NumberAnimation {
                    duration: Kit.Tokens.fade
                }
            }
            Keys.onPressed: (event) => event.accepted = moonrise.model.takeKey(event.key, event.modifiers)
            TapHandler {
                enabled: program.splashShown && !program.led
                acceptedButtons: Qt.AllButtons
                onTapped: moonrise.model.tick(moonrise.model.length)
            }
            Connections {
                target: Kit.PadRouter
                enabled: moonrise.activeFocus
                function onPressed(button) { moonrise.model.tick(moonrise.model.length) }
            }
            Timer {
                interval: 8
                repeat: true
                running: moonrise.activeFocus && Kit.PadRouter.clockRunning && Kit.PadRouter.pending
                onTriggered: Kit.PadRouter.pump()
            }
        }
        Item {
            id: splashLayer
            objectName: "splashLayer"
            anchors.fill: parent
            visible: (program.themeHost?.splash ?? false) && program.splash && moonrise.opacity > 0
            opacity: moonrise.opacity
        }
        ThemeSplash {
            id: themeSplash
            objectName: "themeSplash"
            anchors.fill: parent
            host: program.themeHost
            shown: program.splash && program.led
            reading: library.loading || !program.lookSettled || !(program.themeHost?.home ?? false) || !(settingsLayer.settingsModel.ready || settingsLayer.settingsModel.problem.length > 0)
            platformLibrary: program.platformLibrary
            sounds: program.navigationSounds
            volume: settingsLayer.settingsModel.ready ? settingsLayer.settingsModel.navigationVolume : 1
        }
        Shortcut {
            enabled: program.debugShortcutReady
            sequence: "Ctrl+Shift+D"
            onActivated: program.toggleDebugRequested()
        }
        Shortcut {
            enabled: program.debugShortcutReady
            sequence: "F12"
            onActivated: program.toggleDebugRequested()
        }
        Shortcut {
            enabled: program.debugShortcutReady && !program.bigScreen && !desktopLayer.desktopModel.gameShown && desktopLayer.desktopModel.view === 3 && desktopLayer.desktopModel.searchQuery.length === 0
            sequence: "Escape"
            onActivated: {
                desktopLayer.desktopModel.closeDebug()
                program.settleFocus()
            }
        }
        Shortcut {
            enabled: program.debugShortcutReady && !program.bigScreen && desktopLayer.desktopModel.gameShown && desktopLayer.desktopModel.debugDocked
            sequence: "Escape"
            onActivated: {
                desktopLayer.desktopModel.debugDocked = false
                program.settleFocus()
            }
        }
    }
}
