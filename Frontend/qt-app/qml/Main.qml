pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Dialogs
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.Endymion
import QtQuick.Controls
import EmuSen.Play as Play
import EmuSen.App
import EmuSen.Esde as Esde

// emusen-qt's window: the screens on the big screen's canvas, the game under them and the Pause Card over it, Moonrise over them at the start until it ends and the library is read, the pads through Endymion (EmuSen_Qt.md §7, EmuSen_Interface.md §22).
Window {
    id: program
    objectName: "program"
    component ToolHolder: Item { property string problem }
    // Shown by the program once its scene graph has adopted the device, as a test harness shows it.
    visible: false
    // Out of full screen, graphics.json's WindowWidth, WindowHeight and WindowResizable, as the start read them; left at 0 where not read whole.
    property int windowedWidth: 0
    property int windowedHeight: 0
    property int savedWindowWidth: 0
    property int savedWindowHeight: 0
    property bool windowResizable: true
    color: Kit.Tokens.voidFill
    property string platformLibrary
    // The game picture's feed, which the program's start names after adopting Serenity's device; 0 draws no game.
    property double feed: 0
    property bool splash: true
    property bool launchMarquee: program.splash
    property bool reducedMotion: false
    // Steam's Game Mode holds the session, as the start read it: the Guide chords' default, and the Home card's fact.
    property bool gameMode: false
    // AppSettings.GuideChords as the start read it: On, or Auto away from Steam's Game Mode.
    property bool guideChords: false
    // What was last asked of the window, apart from the visibility the compositor gives it: the start's (`full_screen`), then the Fullscreen hotkey's.
    property bool fullScreenAsked: false
    property bool bigScreen: true
    // Track full-screen geometry outside nested Game Mode so Gamescope keeps compositor dimensions.
    Binding { target: program; property: "width"; value: program.screen.width; when: program.fullScreenAsked && !program.gameMode && program.screen !== null; restoreMode: Binding.RestoreNone }
    Binding { target: program; property: "height"; value: program.screen.height; when: program.fullScreenAsked && !program.gameMode && program.screen !== null; restoreMode: Binding.RestoreNone }
    // Out of full screen, the setting's size, given when the window is asked out of it and again at the compositor's answer,
    // which Qt's Wayland plugin applies as a size of its own; never later, so a size the player gives the window stays
    // (EmuSen_Qt.md §7.7.H7, The window's size). Nothing is given or held where the setting was not read whole.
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
    // WindowResizable off holds the window at the setting's size, Qt's way: its least and greatest sizes made equal.
    Binding { target: program; property: "minimumWidth"; value: program.windowedWidth; when: !program.fullScreenAsked && !program.windowResizable && program.windowedSizeRead }
    Binding { target: program; property: "maximumWidth"; value: program.windowedWidth; when: !program.fullScreenAsked && !program.windowResizable && program.windowedSizeRead }
    Binding { target: program; property: "minimumHeight"; value: program.windowedHeight; when: !program.fullScreenAsked && !program.windowResizable && program.windowedSizeRead }
    Binding { target: program; property: "maximumHeight"; value: program.windowedHeight; when: !program.fullScreenAsked && !program.windowResizable && program.windowedSizeRead }
    // The EmuSen theme's folder, empty for the reference, and the folders its pictures may come from (EmuSen_Qt.md §3.5).
    property string theme
    property list<string> coverStores
    // The pads the reader opens, by SDL id, where a test names its own; empty for every pad.
    property string onlyPads
    // A file holding Cores' world in place of the back end's, as the recordings script theirs; empty for the back end.
    property string coresWorld
    // The scraper's test seam, its settings' `test` member as JSON (a loopback server and its root), as a test names it.
    property string scraperTest
    // The address Cheats downloads the cheat database from in place of the header's, as a test names its loopback server.
    property string cheatsUrl
    // Optional catalog JSON URL override for ThemesModel tests; empty uses the live ES-DE catalog.
    property string themesCatalogUrl
    // Whether a read the start makes is still out: the library's, the settings', or the pads' first (EmuSen_Qt.md §9.3.2).
    readonly property bool reading: library.loading || !settingsModel.ready || !pads.answered
    // The splash keeps the focus, and every press, until it has faded (one that enters Home, until it has ended and the press that skipped it is let go), so that press is never a screen's.
    readonly property bool splashShown: program.splash && (program.led ? !themeSplash.done : (!moonrise.done || moonrise.opacity > 0))
    // The chosen theme's splash enters Home: it leads the start in Moonrise's place, held so once seen (EmuSen_Qt.md §3.5.3).
    readonly property bool themeLeads: program.themeHost?.leads ?? false
    property bool led: false
    onThemeLeadsChanged: if (program.themeLeads) program.led = true
    // Moonrise waits unseen while the chosen theme's splash is still to be placed, so a splash that enters Home is never under it; a theme that failed places none.
    readonly property bool moonriseHeld: program.led || (chosenTheme.active && (program.themeHost === null || !(program.themeHost.host.ready || program.themeHost.failed) || program.themeHost.splashComing))
    // The help bar's family: Controller type's, or with Automatic the pad last used; a generic pad's glyphs drawn as the Xbox pad's lettered ones, as Mistress does.
    readonly property int padFamily: {
        const family = settingsModel.controllerFamily >= 0 ? settingsModel.controllerFamily : pads.family
        return family === Kit.Families.Generic ? Kit.Families.Xbox : family
    }
    readonly property bool gameShown: screens.shown === Screens.Game
    readonly property bool pauseShown: screens.shown === Screens.Pause
    property bool debugOpen: false
    readonly property bool bigDebugShown: program.bigScreen && (program.debugOpen || screens.shown === Screens.Debug)
    readonly property bool debugShortcutReady: !program.splashShown && !launch.asking && !launch.marqueeShown && !resumeDialog.sheetOpen && !player.session.resumeAsked && !settingsModel.typing && !settingsModel.listening && !settingsModel.listeningPad && !settingsModel.bindingsShown && !settingsModel.shadersShown && !settingsModel.savesShown && !program.rewindOverlayOpen && !program.cheatSearchOpen && !coreSettingsModel.open && !debugWorkbench.cliTyping && !debugWorkbench.hexPadOpen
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
        } else if (desktopModel.gameShown) {
            if (program.themeHost?.desktopPlaying ?? false) {
                player.session.pause()
                desktopModel.openDebug()
                screens.library()
            } else {
                desktopModel.debugDocked = !desktopModel.debugDocked
            }
            program.settleFocus()
        } else {
            if (desktopModel.view === 3)
                desktopModel.closeDebug()
            else
                desktopModel.openDebug()
            program.settleFocus()
        }
    }
    onPauseShownChanged: {
        if (program.pauseShown) {
            program.closingFromOverlay = false
        } else {
            if (program.rewindOverlayOpen || program.cheatSearchOpen) program.closingFromOverlay = true
            pauseScreen.pauseModel.closeRewindWindow()
            program.rewindOverlayOpen = false
            program.cheatSearchOpen = false
            cheatSearchModel.close()
            if (coreSettingsModel.open && coreSettingsModel.live)
                coreSettingsModel.close()
        }
    }
    readonly property bool desktopOverlayShown: !program.bigScreen && (screens.shown === Screens.Page || screens.shown === Screens.Tool || screens.shown === Screens.Cores || screens.shown === Screens.Themes)
    // The chosen theme's host while one is made.
    readonly property ThemeHost themeHost: chosenTheme.item as ThemeHost
    // Why the reference is shown in place of the theme the settings choose, said once the splash has gone.
    property string themeWords
    // An ES-DE theme is the library's look, as the start read the settings, and its navigation sounds are on (EmuSen_Qt.md §4.15).
    property bool esdeChosen: false
    property bool navigationSounds: true
    property bool splashMoonrise: false
    property bool fetchPacks: false
    readonly property Esde.View esdeView: esdeLoader.item as Esde.View
    readonly property bool esdeWanted: program.esdeChosen || library.themed
    // A theme that failed to load, or loaded with nothing to show, gives way to the own look.
    readonly property bool esdeFailed: (program.esdeView?.scene.problem.length ?? 0) > 0 || ((program.esdeView?.scene.revision ?? 0) > 0 && !(program.esdeView?.scene.themed ?? false))
    readonly property bool esdeLook: program.esdeWanted && !program.esdeFailed
    // The splash waits for the look it gives way to: the own look's at once, the theme's once it has loaded or failed.
    readonly property bool lookSettled: !program.esdeWanted || program.esdeFailed || (program.esdeView?.scene.themed ?? false)
    // The game in hand, whose page X opens: the one the theme's focus is on, else the grid's focused game.
    property string inHand
    // A game chosen: asked about where its core waits for approval or its firmware is missing, then recorded as started,
    // opened (resumed where it is the one suspended) and shown.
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
    // A game chosen with a saved state to start from, by its file: a game's page's Resume or state (EmuSen_Qt.md §7.8).
    signal playFrom(string path, string state)
    onPlayFrom: (path, state) => {
        player.session.forceFresh = false
        player.session.startState = state
        launch.prepare(path)
    }
    // Every notice is raised here, and words that say nothing (a model's cleared problem) raise none (EmuSen_Qt.md §7.9).
    signal said(string words, bool attention, bool overGame)
    onSaid: (words, attention, overGame) => { if (words.length > 0) notices.raise(words, attention, overGame) }
    // Completes session handoff after pre-launch prompts and optional 3-second Launch Marquee.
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
            const meta = settingsModel.marqueeMetaFor(key)
            launch.beginMarquee(key, meta.biosTitle ?? key, meta.system ?? key, meta.planet ?? 0, meta.core ?? "", meta.face ?? "", meta.shader ?? "", meta.biosSlot ?? "", "", "", true)
            return
        }
        player.session.openConsole(key)
    }
    signal settleFocus()
    onSettleFocus: {
        if (program.splashShown || player.session.resumeAsked || resumeDialog.sheetOpen || launch.asking || launch.marqueeShown)
            return
        if (!program.bigScreen) {
            if (settingsEclipseBindings.focus)
                settingsEclipseBindings.forceActiveFocus()
            else if (settingsEclipseShaders.focus)
                settingsEclipseShaders.forceActiveFocus()
            else if (settingsEclipseSaves.focus)
                settingsEclipseSaves.forceActiveFocus()
            else if (settingsThemeTypingScope.active && settingsThemeTypingScope.focus)
                settingsThemeTypingScope.forceActiveFocus()
            else if (settingsThemeListener.focus)
                settingsThemeListener.forceActiveFocus()
            else if (themesLoader.active && themesLoader.focus)
                themesLoader.forceActiveFocus()
            else if (coresLoader.active && coresLoader.focus)
                coresLoader.forceActiveFocus()
            else if (jobsLoader.active && jobsLoader.focus)
                jobsLoader.forceActiveFocus()
            else if (pageScreen.visible && screens.shown === Screens.Page)
                pageScreen.focusActive()
            else if (chosenTheme.active && chosenTheme.focus)
                chosenTheme.forceActiveFocus()
            else if (desktopShell.focus)
                desktopShell.forceActiveFocus()
            else if (player.focus)
                player.forceActiveFocus()
            else
                shell.forceActiveFocus()
        } else if (settingsThemeTypingScope.active && settingsThemeTypingScope.focus) {
            settingsThemeTypingScope.forceActiveFocus()
        } else if (coreSettingsLoader.active && coreSettingsLoader.focus) {
            coreSettingsLoader.forceActiveFocus()
        } else if (debugLoader.active && debugLoader.focus) {
            debugLoader.forceActiveFocus()
        } else if (player.focus) {
            player.forceActiveFocus()
        } else if (settingsEclipseBindings.focus) {
            settingsEclipseBindings.forceActiveFocus()
        } else if (settingsEclipseShaders.focus) {
            settingsEclipseShaders.forceActiveFocus()
        } else if (settingsEclipseSaves.focus) {
            settingsEclipseSaves.forceActiveFocus()
        } else if (rewindWindowLoader.active && rewindWindowLoader.focus) {
            rewindWindowLoader.forceActiveFocus()
        } else if (cheatSearchLoader.active && cheatSearchLoader.focus) {
            cheatSearchLoader.forceActiveFocus()
        } else if (pauseScreen.visible && program.pauseShown) {
            pauseScreen.focusActive()
        } else if (homeCardScreen.visible && screens.shown === Screens.HomeCard) {
            homeCardScreen.focusActive()
        } else if (pageScreen.visible && screens.shown === Screens.Page && !(program.themeHost?.pageDrawn ?? false)) {
            pageScreen.focusActive()
        } else if (collectionsEclipse.visible) {
            collectionsEclipse.focusActive()
        } else if (toolsEclipse.visible) {
            toolsEclipse.focusActive()
        } else if (chosenTheme.active && chosenTheme.focus) {
            chosenTheme.forceActiveFocus()
        } else if (esdeLoader.focus) {
            esdeLoader.forceActiveFocus()
        } else if (settingsSlot.focus) {
            settingsSlot.forceActiveFocus()
        } else if (themesLoader.focus) {
            themesLoader.forceActiveFocus()
        } else if (coresLoader.focus) {
            coresLoader.forceActiveFocus()
        } else if (jobsLoader.focus) {
            jobsLoader.forceActiveFocus()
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
    // Every item under one, so a key no screen takes reaches it: a hotkey's action away from the game, as Mistress's
    // window heard a key its views passed on (EmuSen_Qt.md §7.7.H8). Over the game, Game.qml hears the keys first.
    Item {
        id: shell
        objectName: "shell"
        anchors.fill: parent
        Keys.onPressed: (event) => event.accepted = (!program.gameShown || (!program.bigScreen && !player.activeFocus)) && player.session.awayKey(event.key, event.modifiers, true, event.isAutoRepeat, !program.pauseShown && !desktopModel.gameShown)
        Keys.onReleased: (event) => event.accepted = (!program.gameShown || (!program.bigScreen && !player.activeFocus)) && player.session.awayKey(event.key, event.modifiers, false, event.isAutoRepeat, !program.pauseShown && !desktopModel.gameShown)

        LaunchModel {
            id: launch
            objectName: "launch"
            platformLibrary: program.platformLibrary
            cores: library.cores
            onReady: (path) => {
                if (screens.eclipse && program.bigScreen && program.launchMarquee && launch.marqueeDurationMs > 0) {
                    const consoleKey = library.consoleOf(path)
                    const meta = settingsModel.marqueeMetaFor(consoleKey)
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
            settingsModel: settingsModel
            gameRunning: player.session.running
            lastPlayed: library.lastPlayed
            inHand: program.inHand
            pauseGame: player.session.game
            found: games.count > 0
            themed: program.esdeLook
            bigScreen: program.bigScreen
            onQuit: power.finishQuit(player.session.saveForPower(true))
            onPowerAsked: (key) => power.trigger(key, player.session.running)
            // The suspended game resumes as its screen comes back: the Home card's Continue, or resume() (a library's Continue, Exit to Library over the library).
            onResumed: player.session.resume()
            // Start Console's row: the console starts with nothing in it, and its screen follows the session's start.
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
        // Reduced motion as the start read it until Settings has read the settings, then as they say; the text size, which
        // the kit's tokens scale by, and the variant as they say (EmuSen_Qt.md §7.7).
        Binding {
            target: Kit.Tokens
            property: "reducedMotion"
            value: settingsModel.ready ? settingsModel.reducedMotion : program.reducedMotion
        }
        Binding {
            target: Kit.Tokens
            property: "textSize"
            value: settingsModel.textSize
        }
        Binding {
            target: Kit.Tokens
            property: "variant"
            value: settingsModel.light ? Kit.Variants.Light : Kit.Variants.Dark
            when: settingsModel.ready
        }
        Binding {
            target: Kit.Tokens
            property: "tone"
            value: settingsModel.appearanceTone
            when: settingsModel.ready
        }
        Binding {
            target: Kit.Tokens
            property: "form"
            value: program.bigScreen ? Kit.Forms.BigScreen : Kit.Forms.Desktop
        }
        LibraryModel {
            id: library
            objectName: "library"
            platformLibrary: program.platformLibrary
            fetchPacks: program.fetchPacks
            // The grid's Year and Rating sort by the scraper's facts, read for the own look only while one of them is chosen.
            byFacts: games.byFacts || chosenTheme.active || (!program.bigScreen && desktopShell.active)
        }
        PadReader {
            id: pads
            objectName: "pads"
            platformLibrary: program.platformLibrary
            onlyPads: program.onlyPads
            // While Guide is held for its chords the game hears nothing, as Mistress keeps the pad from it.
            gameMuted: Kit.PadRouter.guideHeld
            // A theme's screens hear the pad through their own engine's router (EmuSen_Qt.md §3.5.2); while a binding listens
            // for the pad's press, the interface hears none of it, and while the tester runs, only its B and the releases (EmuSen_Qt.md §7.7.H).
            // A release also goes to every engine's router, so one the focus left while the button was down lets it go, and its
            // next press is a press (EmuSen_Qt.md §3.5.2).
            onButton: (button, down) => {
                if (!down) {
                    program.themeHost?.feed.push(button, false)
                    referenceHost.feed.push(button, false)
                    Kit.PadRouter.push(button, false)
                }
                settingsModel.listeningPad ? undefined : settingsModel.testing ? (settingsModel.testerButton(button, down, Kit.PadRouter.swapAcceptBack) ? Kit.PadRouter.push(button, down) : undefined) : (launch.marqueeShown || settingsModel.savesShown || coreSettingsModel.open) ? Kit.PadRouter.push(button, down) : (!(settingsModel.typing || screens.shown === Screens.Search) && down && noticePresenter.takePad(button)) ? undefined : program.themeHost?.holdsFocus ? program.themeHost.feed.push(button, down) : referenceHost.holdsFocus ? referenceHost.feed.push(button, down) : Kit.PadRouter.push(button, down)
            }
            onSeatsChanged: settingsModel.seatsChanged()
            // A pad come or gone, told where Controller notices is on, over a game too (EmuSen_Input.md §8.13.5).
            onNotice: (words) => {
                if (settingsModel.controllerNotices)
                    program.said(words, false, true)
            }
        }
        // Swap A and B in menus, once Settings has read the settings; the tester and the help bar's glyphs read the router's (EmuSen_Qt.md §7.7.H3).
        Binding {
            target: Kit.PadRouter
            property: "swapAcceptBack"
            value: settingsModel.swapButtons
            when: settingsModel.ready
        }
        // Rumble turned while a game runs reaches it at once.
        Binding {
            target: player.session
            property: "rumble"
            value: settingsModel.rumble
            when: settingsModel.ready
        }
        // Volume, Output, Sync to display and Pause in background changed while a game runs reach it at once.
        Binding {
            target: player.session
            property: "volume"
            value: settingsModel.volume
            when: settingsModel.ready
        }
        Binding {
            target: player.session
            property: "output"
            value: settingsModel.output
            when: settingsModel.ready
        }
        Binding {
            target: player.session
            property: "syncToDisplay"
            value: settingsModel.syncToDisplay
            when: settingsModel.ready
        }
        Binding {
            target: player.session
            property: "pauseInBackground"
            value: settingsModel.pauseInBackground
            when: settingsModel.ready
        }
        // Home's lines that change with the time: the status line and the paused game's facts.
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
        // The machine's battery, asked of the platform library on start and then every `every` ms (EmuSen_RustPlatform.md §58.3).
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
        // The game, under the screens: in front on its own screen, paused under the Pause Card, and behind Home while it is suspended there, where Continue draws its picture.
        Play.Game {
            id: player
            objectName: "game"
            anchors.fill: parent
            visible: program.gameShown || program.pauseShown || (program.bigScreen && screens.shown === Screens.Home && player.session.running)
            inFront: program.gameShown && !player.session.resumeAsked && !resumeDialog.sheetOpen
            gameMode: program.gameMode
            // As the start read them until the settings are read, then as they say, changed on the screen or not.
            guideChords: settingsModel.ready ? settingsModel.guideChords : program.guideChords
            showStatusText: settingsModel.showStatusText
            showFps: settingsModel.showFps
            showStatusBar: settingsModel.showStatusBar
            focus: (program.gameShown || (!program.bigScreen && program.pauseShown)) && !player.session.resumeAsked && !resumeDialog.sheetOpen && !program.desktopOverlayShown && !program.bigDebugShown && (program.bigScreen || (!desktopModel.drawerOpen && !desktopModel.debugDocked))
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
                    desktopModel.drawerOpen = !desktopModel.drawerOpen
                }
            }
            // The window's hotkeys: Exit to Library suspends the game to the library as the card's Back to Library does,
            // Fullscreen turns the window's full screen, as Mistress's `ToggleFullScreen`.
            onExitAsked: {
                player.session.pause()
                screens.library()
            }
            onBigScreenAsked: program.bigScreen = !program.bigScreen
            onFullScreenAsked: program.applyFullScreenToggle()
        }
        // The grid's games: the section shown, sorted, narrowed and searched as the List card and the search ask; a theme's
        // Games screen draws them (EmuSen_Qt.md §3.2, Browse).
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
        // The reference theme, EmuSen's own look, drawing every role the chosen theme does not (EmuSen_Qt.md §3.5).
        ThemeHost {
            id: referenceHost
            objectName: "reference"
            anchors.fill: parent
            visible: program.bigScreen && !program.gameShown && !program.bigDebugShown
            folder: (!program.esdeLook && !(chosenTheme.active && (!program.themeHost || (!program.themeHost.host.ready && !program.themeHost.failed) || ((program.themeHost.home ?? false) && (program.themeHost.consoles ?? false) && (program.themeHost.games ?? false))))) ? BuiltInThemes.reference : ""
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
                // Home's games are in hand too, and leave the grid's focus where it was.
                if (screens.shown !== Screens.Home && games.rowOf(game) >= 0)
                    games.focused = games.rowOf(game)
            }
        }
        DesktopModel {
            id: desktopModel
            objectName: "desktopModel"
            library: library
            session: player.session
            settings: settingsModel
            themeName: program.themeHost ? program.themeHost.host.name : ""
            hasGame: player.session.running
            gamePaused: player.session.paused
            gameShown: program.gameShown || program.pauseShown
            fullScreen: program.fullScreenAsked
            controllers: pads.connected
            clockText: clock.shortTime
            battery: machineBattery.level
            onLaunchRequested: (path) => program.play(path)
            onLaunchFromRequested: (path, state) => program.playFrom(path, state)
            onResumeRequested: screens.resume()
            onOpenFolderRequested: (path) => folders.open(path)
            onPageRequested: (path) => {
                program.inHand = path
                screens.openGame(path)
            }
            onDoorRequested: (name) => screens.openDesktopDoor(name)
            onToggleFullScreenRequested: program.applyFullScreenToggle()
        }
        Connections {
            target: desktopModel
            function onDrawerOpenChanged() { program.settleFocus() }
        }
        ThemesModel {
            id: desktopThemesModel
            objectName: "desktopFeedThemesModel"
            platformLibrary: program.platformLibrary
            builtIns: BuiltInThemes.manifests
            open: !program.bigScreen && (program.themeHost?.hasDesktopFace ?? false)
            onUsed: (folder) => program.theme = folder
            onRestyled: (esde) => {
                program.esdeChosen = program.esdeChosen && esde
                library.restyle()
            }
        }
        ToolsHubModel {
            id: desktopToolsModel
            objectName: "desktopFeedToolsModel"
            library: library
            settings: settingsModel
            screens: screens
        }
        CollectionsEclipseModel {
            id: desktopCollectionsModel
            objectName: "desktopFeedCollectionsModel"
            library: library
            screens: screens
        }
        Connections {
            target: library
            enabled: !program.bigScreen && (program.themeHost?.hasDesktopFace ?? false)
            function onLoadingChanged() { desktopToolsModel.refresh() }
            function onToolSummariesChanged() { desktopToolsModel.refresh() }
            function onMetadataChanged() { desktopToolsModel.refresh() }
        }
        Connections {
            target: library
            enabled: !program.bigScreen && (program.themeHost?.hasDesktopFace ?? false)
            function onLoadingChanged() { desktopCollectionsModel.refresh() }
            function onCollectionsChanged() { desktopCollectionsModel.refresh() }
        }
        Connections {
            target: settingsModel
            enabled: !program.bigScreen && (program.themeHost?.hasDesktopFace ?? false)
            function onReadyChanged() { desktopToolsModel.refresh() }
            function onSaved() { desktopToolsModel.refresh() }
        }
        Connections {
            target: program
            enabled: !program.bigScreen
            function onBigScreenChanged() { desktopModel.refresh() }
        }
        Connections {
            target: library
            enabled: !program.bigScreen
            function onLoadingChanged() { desktopModel.refresh() }
            function onHomeLinesChanged() { desktopModel.refresh() }
            function onMetadataChanged() { desktopModel.refresh() }
        }
        Connections {
            target: settingsModel
            enabled: !program.bigScreen
            function onReadyChanged() { desktopModel.refresh() }
            function onSectionChanged() { desktopModel.refresh() }
            function onTrailChanged() { desktopModel.refresh() }
            function onDataChanged() { desktopModel.refresh() }
            function onModelReset() { desktopModel.refresh() }
            function onFocusedChanged() { desktopModel.refresh() }
        }
        Connections {
            target: player.session
            enabled: !program.bigScreen
            function onCardFactsChanged() { desktopModel.refresh() }
            function onFpsWordsChanged() { desktopModel.refresh() }
            function onSlotChanged() { desktopModel.refresh() }
            function onSpeedChanged() { desktopModel.refresh() }
            function onMasterCheatsChanged() { desktopModel.refresh() }
        }
        SysTelemetryModel {
            id: sysTelemetry
            objectName: "sysTelemetry"
            platformLibrary: program.platformLibrary
            active: !program.splashShown && (program.bigDebugShown || (!program.bigScreen && (desktopModel.view === 3 || desktopModel.debugDocked || screens.shown === Screens.Debug)))
        }
        DebugWorkbenchModel {
            id: debugWorkbench
            objectName: "debugWorkbench"
            platformLibrary: program.platformLibrary
            session: player.session
            telemetry: sysTelemetry
            open: program.bigDebugShown || (!program.bigScreen && (desktopModel.view === 3 || desktopModel.debugDocked || screens.shown === Screens.Debug))
        }
        Timer {
            interval: 200
            repeat: true
            running: debugWorkbench.open && debugWorkbench.autoRefresh
            onTriggered: debugWorkbench.refresh()
        }
        Connections {
            target: screens
            enabled: !program.bigScreen
            function onShownChanged() { desktopModel.syncDebugScreen(screens.shown === Screens.Debug) }
        }
        Connections {
            target: desktopModel
            enabled: !program.bigScreen && (desktopModel.view === 3 || desktopModel.debugDocked || screens.shown === Screens.Debug)
            function onViewChanged() { screens.exitDebugIf(desktopModel.view === 3) }
            function onDebugDockedChanged() { debugWorkbench.refresh() }
        }
        Connections {
            target: desktopModel
            enabled: !program.bigScreen && (desktopModel.view === 3 || desktopModel.debugDocked)
            function onViewChanged() { debugWorkbench.refresh() }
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
                debugModel: debugWorkbench
                telemetry: sysTelemetry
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
            world: screens.shown === Screens.Settings ? settingsModel.world : program.coresWorld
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
        Loader {
            id: desktopShell
            objectName: "desktopShellLoader"
            anchors.fill: parent
            active: !program.bigScreen && !program.splashShown
            visible: active
            focus: active && !(program.themeHost?.takesFocus ?? false) && !(desktopModel.gameShown && !desktopModel.drawerOpen && !desktopModel.debugDocked) && !settingsModel.bindingsShown && !settingsModel.shadersShown && !settingsModel.typing && !settingsModel.listening && !program.desktopOverlayShown
            onFocusChanged: program.settleFocus()
            onLoaded: {
                desktopModel.refresh()
                program.settleFocus()
            }
            onActiveChanged: if (!active) program.settleFocus()
            sourceComponent: DesktopShell {
                model: desktopModel
                session: player.session
                settings: settingsModel
                library: library
                debugModel: debugWorkbench
                telemetry: sysTelemetry
                platformLibrary: program.platformLibrary
                builtInManifests: BuiltInThemes.manifests
                themedViewActive: !program.bigScreen && (desktopModel.gameShown ? (program.themeHost?.desktopPlaying ?? false) : desktopModel.view === 0 ? (program.themeHost?.desktopLibrary ?? false) : desktopModel.view === 1 ? (program.themeHost?.desktopTable ?? false) : desktopModel.view === 2 ? (program.themeHost?.desktopSettings ?? false) : false)
                onBigPictureRequested: program.bigScreen = true
                onFullScreenRequested: program.applyFullScreenToggle()
                onLibraryRequested: {
                    player.session.pause()
                    screens.library()
                }
                onDisplaySettingsRequested: {
                    player.session.pause()
                    screens.library()
                }
                onFullDebugRequested: {
                    player.session.pause()
                    screens.library()
                }
                onThemeUsed: (folder) => program.theme = folder
                onThemeRestyled: (esde) => program.esdeChosen = program.esdeChosen && esde
            }
        }
        // The chosen EmuSen theme's screens over the reference's, each where the theme provides it and has not failed; the host and
        // its engine are made only while a theme other than the reference is chosen (EmuSen_Qt.md §3.5.2, §9.3.5).
        Loader {
            id: chosenTheme
            objectName: "chosenTheme"
            anchors.fill: parent
            active: program.theme.length > 0 && program.theme !== BuiltInThemes.reference && (!program.esdeLook || !program.bigScreen)
            // A Loader is a focus scope: it takes the focus while one of the theme's screens is to hold it.
            focus: program.themeHost?.takesFocus ?? false
            onFocusChanged: program.settleFocus()
            onActiveChanged: if (!active) program.settleFocus()
            sourceComponent: ThemeHost {
                objectName: "theme"
                visible: (((!program.gameShown && !( !program.bigScreen && program.pauseShown )) || (!program.bigScreen && (program.themeHost?.desktopPlaying ?? false))) && !program.desktopOverlayShown) && !program.bigDebugShown
                bigScreen: program.bigScreen
                desktopView: desktopModel.view
                desktopGameShown: program.gameShown || program.pauseShown
                desktopPlayingInputs: !program.bigScreen && desktopModel.drawerOpen && !program.desktopOverlayShown
                onBigScreenRequested: (big) => program.bigScreen = big
                onDesktopDoorRequested: (name) => screens.openDesktopDoor(name)
                onDesktopLibraryRequested: {
                    player.session.pause()
                    screens.library()
                }
                onDesktopShadersRequested: {
                    if (desktopModel.gameShown) {
                        player.session.pause()
                        screens.library()
                    }
                    desktopModel.view = 2
                }
                onDesktopDebugRequested: screens.library()
                onSplashSkipped: themeSplash.skipAsked()
                onFreshPlayed: (path) => program.playFresh(path)
                onConsoleStarted: (key) => program.startConsoleFlow(key)
                onToolRequested: (key) => screens.openTool(key)
                onFullScreenToggleRequested: program.applyFullScreenToggle()
                // Loaded once the host is whole, so its connections hear the new engine and feed it the models as they stand.
                folder: chosenTheme.status === Loader.Ready ? program.theme : ""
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
                variant: Kit.Tokens.variant
                tone: Kit.Tokens.tone
                swap: Kit.PadRouter.swapAcceptBack
                inputs: !program.splashShown && !program.desktopOverlayShown && !launch.marqueeShown && !settingsModel.savesShown && !coreSettingsModel.open
                splashShown: program.splashShown
                splashLayer: splashLayer
                splashLeading: program.led && program.splashShown
                splashTime: themeSplash.time
                splashEase: themeSplash.ease
                splashMoonrise: program.splashMoonrise
                settingsModel: settingsModel
                pageModel: pageScreen.page
                desktopModel: desktopModel
                themesModel: desktopThemesModel
                toolsModel: desktopToolsModel
                collectionsModel: desktopCollectionsModel
                onPlayed: (path) => program.play(path)
                onFavourite: (path) => library.toggleFavourite(path)
                onResumed: screens.resume()
                onBacked: screens.shown === Screens.Consoles ? screens.back() : games.back()
                onFocused: (game) => {
                    program.inHand = game
                    // Home's games are in hand too, and leave the grid's focus where it was.
                    if (screens.shown !== Screens.Home && games.rowOf(game) >= 0)
                        games.focused = games.rowOf(game)
                }
            }
        }
        // The chosen theme's token overrides on the program's engine too, which Settings, the cards, the page, the Pause Card, the
        // tools and the notices read; the kit's with none, the reference's or an ES-DE theme (EmuSen_Qt.md §3.5.1).
        ThemeStyle {
            id: themeStyle
            objectName: "themeStyle"
            host: program.themeHost?.host ?? null
            bigScreen: program.bigScreen
        }
        Connections {
            target: program.themeHost?.host ?? null
            function onGenerationChanged() { themeStyle.restyle() }
        }
        // The ES-DE theme's view in place of Home, Choose a console and the grid while it is the library's look, in window pixels;
        // kept under the cards and while a game plays, so the library comes back where it was left (EmuSen_Qt.md §4.15).
        Loader {
            id: esdeLoader
            objectName: "esde"
            // Under a card or another screen the view is drawn and nothing on it is reached: a backdrop to the gate, as the
            // own look's screens are under a card (ThemeHost's slots; EmuSen_Qt.md §7.9).
            property bool backdrop: screens.shown !== Screens.Esde
            anchors.fill: parent
            enabled: !esdeLoader.backdrop
            active: program.esdeWanted
            visible: program.bigScreen && program.esdeLook && !program.gameShown && !program.pauseShown
            focus: program.bigScreen && program.esdeLook && screens.shown === Screens.Esde && !program.splashShown
            onFocusChanged: program.settleFocus()
            onLoaded: program.settleFocus()
            onActiveChanged: if (!active) program.settleFocus()
            sourceComponent: Esde.View {
                settings: library.esdeSettings
                shelves: library.esdeShelves
                media: library.esdeMedia
                presence: library.esdePresence
                family: program.padFamily
                // A card or another screen over the view is ES-DE's open menu: the help takes its dimmed look.
                menuOpen: esdeLoader.backdrop
            }
        }
        // The view hears the pad through the router, which pumps while the view holds the focus, as a Frame's does.
        Timer {
            interval: 8
            repeat: true
            running: esdeLoader.activeFocus && Kit.PadRouter.clockRunning && Kit.PadRouter.pending
            onTriggered: Kit.PadRouter.pump()
        }
        // What the view asks of the program: a game played, a favourite turned, Start's Home card, Select's List card, a sound.
        Connections {
            target: program.esdeView?.scene ?? null
            function onPlayed(path) { program.play(path) }
            function onFavourite(path) { library.toggleFavourite(path) }
            function onMenu() { screens.home() }
            function onOptions() { screens.list() }
            function onCued(name) { cues.play(name, program.esdeView.scene.view) }
        }
        Connections {
            target: program.esdeView?.scene ?? null
            function onPlayed(path) { cues.launch() }
            function onFavourite(path) { cues.favourite() }
        }
        // The theme's navigation sounds, else the kit's, through Endymion's interface player; made only for an ES-DE theme.
        EsdeCues {
            id: cues
            objectName: "cues"
            platformLibrary: program.esdeWanted ? program.platformLibrary : ""
            sounds: program.esdeView?.scene.sounds ?? ""
            on: program.navigationSounds
        }
        // Sound volume, once Settings has read the settings; a step of its row is heard from the next sound.
        Binding {
            target: cues
            property: "volume"
            value: settingsModel.navigationVolume
            when: settingsModel.ready
        }
        // A sound of the theme's that did not open or play, said once the splash has gone.
        Timer {
            interval: Kit.Tokens.fade
            running: !program.splashShown && program.esdeLook && cues.problem.length > 0
            onTriggered: notices.raise(cues.problem, true, false)
        }
        // Why the ES-DE theme gave way to the own look, said once the splash has gone.
        Timer {
            interval: Kit.Tokens.fade
            running: !program.splashShown && program.esdeWanted && (program.esdeView?.scene.problem.length ?? 0) > 0
            onTriggered: program.said(program.esdeView.scene.problem, true, false)
        }
        SearchScreen {
            screens: screens
            games: games
            host: referenceHost
            padFamily: program.padFamily
            gameShown: program.gameShown
            splashShown: program.splashShown
            bigScreen: program.bigScreen
            clock: clock
            battery: machineBattery.level
            library: library
        }
        ListCardScreen {
            screens: screens
            library: library
            games: games
            padFamily: program.padFamily
            esdeLook: program.esdeLook
            esdeView: program.esdeView
            bigScreen: program.bigScreen
            clock: clock
            battery: machineBattery.level
        }
        // Settings, from Home's Settings place and the Home card's Settings row (EmuSen_Qt.md §7.7); its Library ▸ Themes opens
        // the Themes tab.
        SettingsModel {
            id: settingsModel
            objectName: "settingsModel"
            platformLibrary: program.platformLibrary
            cores: library.cores
            builtIns: BuiltInThemes.manifests
            themedSettings: program.bigScreen ? (program.themeHost?.settings ?? false) : (program.themeHost?.desktopSettings ?? false)
            eclipseShaders: screens.eclipse
            open: (program.bigScreen && (screens.shown === Screens.Settings || (screens.shown === Screens.HomeCard && screens.homeCardOrigin === Screens.Settings) || (program.pauseShown && !settingsModel.ready))) || (!program.bigScreen && (desktopModel.view === 2 || program.gameShown || (program.pauseShown && !settingsModel.ready)))
            facts: library.loading ? "" : library.settingsFacts(player.session.running ? player.session.game : "")
            gamePads: pads.gamePads
            gameMode: program.gameMode
            onDoor: (name) => program.bigScreen ? screens.act(name) : desktopModel.handleSettingsDoor(name)
            // A shader's lever moved: the running game's picture follows it at once (EmuSen_Qt.md §1.8.10).
            onLever: (system, id, value) => player.session.setLever(system, id, value)
            onOpenFolder: (path) => folders.open(path)
            onChooseFolder: (key, start) => folders.choose(key, start)
            onThemeUsed: (folder) => program.theme = folder
            onCoreOptionsAsked: (system, coreName) => coreSettingsModel.openForConsole(system)
            onThemeRestyled: (esde) => {
                program.esdeChosen = program.esdeChosen && esde
                library.restyle()
            }
            // What Settings saved reaches the library's read as it closes: the media viewer plays at the Volume saved (EmuSen_Qt.md §4.14),
            // and a suspended game's picture is drawn as its display settings now ask (§1.8.10).
            onSaved: {
                library.refresh()
                player.session.readPicture()
                if (program.platformLibrary.length > 0)
                    program.coverStores = BuiltInThemes.refreshCoverStores(program.platformLibrary, program.coverStores)
            }
        }
        // The program's folder actions (EmuSen_Qt.md §7.7.E): one shown in the system's file manager, one chosen in the
        // system's own folder dialog (through the desktop portal where there is one), whose answer the row's model saves.
        Folders {
            id: folders
            objectName: "folders"
            onDialogAsked: folderDialog.open()
            onChosen: (key, path) => settingsModel.setFolder(key, path)
        }
        FolderDialog {
            id: folderDialog
            currentFolder: folders.dialogFolder
            onAccepted: folders.accepted(folderDialog.selectedFolder)
            onRejected: folders.rejected()
        }
        // Made only while shown, so a change to the settings costs no frame behind another screen (EmuSen_Qt.md §9.3.2).
        Loader {
            id: settingsSlot
            objectName: "settingsSlot"
            anchors.fill: parent
            // The chosen theme's Settings stands in its place where the theme draws one (EmuSen_Qt.md §3.2, `Settings`).
            active: program.bigScreen && screens.shown === Screens.Settings && !(program.themeHost?.settings ?? false) && !(screens.eclipse && screens.settingsShadersTool)
            focus: active && !coreSettingsModel.open
            onActiveChanged: if (!active) program.settleFocus()
            // Opened again on the row it was left on, which the model holds, before the frame's own row is written back.
            onLoaded: {
                const shown = settingsSlot.item as SettingsScreen
                shown.layout.focusRow(settingsModel.focused)
                shown.placed = true
                program.settleFocus()
            }
            sourceComponent: SettingsScreen {
                settings: settingsModel
                padFamily: program.padFamily
                inputs: !program.splashShown
                onBacked: screens.back()
                onActed: (key) => screens.act(key)
            }
        }
        // Settings.qml's answers to the model while the chosen theme's Settings is shown (EmuSen_Qt.md §3.2, `Settings`).
        Connections {
            target: settingsModel
            enabled: program.bigScreen ? (((program.themeHost?.settings ?? false) || (screens.eclipse && screens.settingsShadersTool)) && screens.shown === Screens.Settings) : ((program.themeHost?.desktopSettings ?? false) && desktopModel.view === 2 && !desktopModel.gameShown)
            function onLeft() { screens.back() }
            function onPassed(key) { screens.act(key) }
            function onRefocus(row) { settingsModel.setFocused(row) }
        }
        Connections {
            target: settingsModel
            enabled: program.bigScreen ? (screens.shown === Screens.Pause || (((program.themeHost?.settings ?? false) || (screens.eclipse && screens.settingsShadersTool)) && screens.shown === Screens.Settings)) : ((program.themeHost?.desktopSettings ?? false) && desktopModel.view === 2 && !desktopModel.gameShown)
            function onTypeWords(start) { settingsThemeTypist.setText(start, start.length) }
        }
        // Eclipse Controller Bindings (#12) and Keyboard Keys (#75), program-drawn over themed Settings.
        Loader {
            id: settingsEclipseBindings
            objectName: "settingsEclipseBindings"
            anchors.fill: parent
            active: !program.splashShown && settingsModel.bindingsShown && (program.bigScreen ? ((program.themeHost?.settings ?? false) && screens.shown === Screens.Settings) : (desktopModel.view === 2 && !desktopModel.gameShown))
            focus: active && !player.session.resumeAsked
            onActiveChanged: if (!active) program.settleFocus()
            sourceComponent: ControllersEclipse {
                settings: settingsModel
                padFamily: program.padFamily
                battery: machineBattery.level
                clockText: clock.shortTime
                inputs: !program.splashShown && !player.session.resumeAsked
            }
        }
        // Eclipse Shaders (#20), program-drawn over themed Settings or from Tools -> Shaders.
        Loader {
            id: settingsEclipseShaders
            objectName: "settingsEclipseShaders"
            anchors.fill: parent
            active: !program.splashShown && settingsModel.shadersShown && screens.eclipse && (program.bigScreen ? (((program.themeHost?.settings ?? false) || screens.settingsShadersTool) && screens.shown === Screens.Settings) : (desktopModel.view === 2 && !desktopModel.gameShown))
            focus: active && !settingsModel.typing && !player.session.resumeAsked
            onFocusChanged: if (settingsEclipseShaders.focus) settingsEclipseShaders.forceActiveFocus()
            onLoaded: if (settingsEclipseShaders.focus) settingsEclipseShaders.forceActiveFocus()
            onActiveChanged: if (!active) program.settleFocus()
            sourceComponent: ShadersEclipse {
                settings: settingsModel
                session: player.session
                hostFeed: program.feed
                padFamily: program.padFamily
                battery: machineBattery.level
                clockText: clock.shortTime
                inputs: !program.splashShown && !player.session.resumeAsked
                rightStickX: pads.rightStickX
            }
        }
        // Tool 7: Eclipse 2.0 3-column Memory Cards & Saves workbench.
        Loader {
            id: settingsEclipseSaves
            objectName: "settingsEclipseSaves"
            anchors.fill: parent
            active: !program.splashShown && settingsModel.savesShown && screens.eclipse && (program.bigScreen ? (((program.themeHost?.settings ?? false) || screens.shown === Screens.Settings) && screens.shown === Screens.Settings) : (desktopModel.view === 2 && !desktopModel.gameShown))
            focus: active && !settingsModel.typing && !player.session.resumeAsked
            onFocusChanged: if (settingsEclipseSaves.focus) settingsEclipseSaves.forceActiveFocus()
            onLoaded: if (settingsEclipseSaves.focus) settingsEclipseSaves.forceActiveFocus()
            onActiveChanged: if (!active) program.settleFocus()
            sourceComponent: MemoryCardsEclipse {
                settings: settingsModel
                padFamily: program.padFamily
                battery: machineBattery.level
                clockText: clock.shortTime
                inputs: !program.splashShown && !player.session.resumeAsked
            }
        }
        // Docked keyboard overlay for Profiles, Shader parameters search and ScreenScraper log-in while Eclipse draws Settings.
        Kit.KeyboardModel {
            id: settingsThemeTypist
            objectName: "settingsThemeTypist"
            onClosed: settingsModel.typed(settingsThemeTypist.text)
        }
        Timer {
            interval: 0
            running: !settingsModel.typing && settingsThemeTypist.text.length > 0
            onTriggered: settingsThemeTypist.setText("", 0)
        }
        Loader {
            id: settingsThemeTypingScope
            anchors.fill: parent
            active: !program.splashShown && settingsModel.typing && (program.bigScreen ? (screens.shown === Screens.Pause || (((program.themeHost?.settings ?? false) || (screens.eclipse && screens.settingsShadersTool)) && screens.shown === Screens.Settings)) : (desktopModel.view === 2 && !desktopModel.gameShown))
            focus: active
            onFocusChanged: if (focus) program.settleFocus()
            onLoaded: if (focus) settingsThemeTypingScope.forceActiveFocus()
            onActiveChanged: if (!active) program.settleFocus()
            sourceComponent: Kit.NormalizedCanvas {
                id: settingsThemeTypingCanvas
                Kit.Frame {
                    id: settingsThemeTyping
                    objectName: "settingsTyping"
                    anchors.fill: parent
                    focus: true
                    padFamily: program.padFamily
                    helpFont: Qt.font({ family: Kit.Tokens.faceText, pixelSize: 20 })
                    helpSpacing: 40
                    helpGlyphGap: 10
                    controller.navigationShown: false
                    help: HelpModel {
                        screen: HelpModel.ToolSearch
                    }
                    Connections {
                        target: settingsThemeTyping.controller
                        function onActionInvoked(key) { settingsThemeTypist.act(key) }
                    }
                    Column {
                        spacing: 12
                        Text {
                            text: settingsModel.typingTitle
                            color: Kit.Tokens.textStrong
                            font.family: Kit.Tokens.faceText
                            font.weight: Kit.Tokens.weightTitle
                            font.pixelSize: Kit.Tokens.fontTitle
                        }
                        Text {
                            text: settingsModel.typingPrompt
                            color: Kit.Tokens.muted
                            font.family: Kit.Tokens.faceText
                            font.pixelSize: Kit.Tokens.fontBody
                        }
                        Text {
                            objectName: "settingsTyped"
                            text: settingsModel.typingDisplay(settingsThemeTypist.text, settingsModel.typingSecret)
                            color: Kit.Tokens.text
                            font.family: Kit.Tokens.faceText
                            font.pixelSize: Kit.Tokens.fontRow
                        }
                    }
                    Item {
                        x: -settingsThemeTyping.safeX
                        y: -settingsThemeTyping.safeY
                        width: settingsThemeTypingCanvas.width
                        height: settingsThemeTypingCanvas.height
                        Kit.Keyboard {
                            objectName: "settingsKeyboard"
                            model: settingsThemeTypist
                            y: 398
                            width: settingsThemeTypingCanvas.width
                            focus: true
                            labelFont: Qt.font({ family: Kit.Tokens.faceText, pixelSize: Kit.Tokens.fontBody })
                        }
                    }
                }
            }
        }
        // Key listener for Hotkeys rebinding while the chosen theme draws Settings (EmuSen_Input.md §10.6).
        FocusScope {
            id: settingsThemeListener
            objectName: "settingsThemeListener"
            focus: !program.splashShown && !settingsModel.bindingsShown && settingsModel.listening && !settingsModel.listeningPad && (program.bigScreen ? ((program.themeHost?.settings ?? false) && screens.shown === Screens.Settings) : (desktopModel.view === 2 && !desktopModel.gameShown))
            onFocusChanged: if (focus) program.settleFocus()
            Keys.onPressed: (event) => event.accepted = settingsModel.heardKey(event.key, event.modifiers)
            Connections {
                target: Kit.PadRouter
                enabled: settingsThemeListener.activeFocus
                function onPressed(button) { settingsModel.padPressed(button) }
            }
            Timer {
                interval: 8
                repeat: true
                running: settingsThemeListener.activeFocus && Kit.PadRouter.clockRunning && Kit.PadRouter.pending
                onTriggered: Kit.PadRouter.pump()
            }
        }
        // A console's options asked for on Choose a console: Settings opens at that console's page (none for an empty one).
        Connections {
            target: screens
            function onSettingsAtChanged() { settingsModel.openConsole(screens.settingsAt) }
        }
        Connections {
            target: screens
            enabled: screens.settingsTool.length > 0
            function onSettingsToolChanged() { screens.applySettingsTool() }
        }
        Connections {
            target: settingsModel
            enabled: screens.shown === Screens.Settings && screens.settingsTool.length > 0
            function onReadyChanged() { screens.applySettingsTool() }
        }
        Connections {
            target: settingsModel
            enabled: screens.shown === Screens.Settings && screens.settingsTool.length > 0 && settingsModel.ready
            function onTrailChanged() { screens.checkToolsSettingsTrail() }
            function onShadersChanged() { screens.checkToolsSettingsTrail() }
        }
        Loader {
            id: themesLoader
            anchors.fill: parent
            active: screens.shown === Screens.Themes
            focus: active
            onActiveChanged: if (!active) program.settleFocus()
            onLoaded: if (focus) program.settleFocus()
            sourceComponent: Item {
                ThemesScreen {
                    objectName: "themes"
                    screens: screens
                    library: library
                    platformLibrary: program.platformLibrary
                    catalogUrl: program.themesCatalogUrl
                    padFamily: program.padFamily
                    splashShown: program.splashShown
                    bigScreen: program.bigScreen
                    onOpenFolder: (path) => folders.open(path)
                    onUsed: (folder) => program.theme = folder
                    // The start's choice of an ES-DE theme is let go once another look is stored.
                    onRestyled: (esde) => program.esdeChosen = program.esdeChosen && esde
                }
            }
        }
        // Cores on the tool screen, from Home's place (EmuSen_Interface.md §15; EmuSen_Qt.md §7.7).
        Loader {
            id: coresLoader
            anchors.fill: parent
            active: screens.shown === Screens.Cores
            focus: active && !coreSettingsModel.open
            onActiveChanged: if (!active) program.settleFocus()
            onLoaded: {
                if (focus) program.settleFocus()
                const shown = coresLoader.item as ToolHolder
                if (shown && shown.problem.length > 0) program.said(shown.problem, true, false)
            }
            sourceComponent: ToolHolder {
                problem: coresTool.problem
                ToolScreen {
                    id: coresTool
                    objectName: "cores"
                    kind: ToolModel.Cores
                    shownAs: Screens.Cores
                    screens: screens
                    platformLibrary: program.platformLibrary
                    cores: library.cores
                    world: program.coresWorld
                    padFamily: program.padFamily
                    splashShown: program.splashShown
                    bigScreen: program.bigScreen
                    clock: clock
                    battery: machineBattery.level
                    consoleCounts: library.loading ? "" : library.settingsFacts("")
                    // Open Folder on a firmware page, through the program's one action for it (EmuSen_Qt.md §7.7.E).
                    onOpenFolder: (path) => folders.open(path)
                    onCoreOptionsAsked: (system, coreName) => coreSettingsModel.openForCore(system, coreName)
                    onSaid: (words) => program.said(words, true, false)
                }
            }
        }
        // A tool of jobs on the same tool screen: Library Manager, Compressed Discs or Packages, or the Scraper, as Screens names it (tools/jobs.rs, tools/scraper.rs).
        Loader {
            id: jobsLoader
            anchors.fill: parent
            active: screens.shown === Screens.Tool
            focus: active
            onActiveChanged: if (!active) program.settleFocus()
            onLoaded: {
                if (focus) program.settleFocus()
                const shown = jobsLoader.item as ToolHolder
                if (shown && shown.problem.length > 0) program.said(shown.problem, true, false)
            }
            sourceComponent: ToolHolder {
                problem: jobsTool.problem
                ToolScreen {
                    id: jobsTool
                    objectName: "jobs"
                    kind: ToolModel.Jobs
                    shownAs: Screens.Tool
                    jobs: screens.tool
                    screens: screens
                    platformLibrary: program.platformLibrary
                    cores: library.cores
                    scraperTest: program.scraperTest
                    cheatsUrl: program.cheatsUrl
                    cheatsGame: screens.cheatsGame
                    sessionGame: player.session.running ? player.session.game : ""
                    masterCheats: player.session.masterCheats
                    clock: clock
                    battery: machineBattery.level
                    padFamily: program.padFamily
                    splashShown: program.splashShown
                    bigScreen: program.bigScreen
                    // The Scraper's run ended: the library shows what it fetched.
                    onLibraryChanged: library.refresh()
                    onCheatsChanged: (path) => {
                        if (player.session.running && player.session.game === path) player.session.reloadCheats()
                    }
                    onCheatsMasterToggled: (on) => player.session.setMasterCheats(on)
                    onOpenFolder: (path) => folders.open(path)
                    onCoreOptionsAsked: (system, coreName) => coreSettingsModel.openForCore(system, coreName)
                    onSaid: (words) => program.said(words, true, false)
                }
            }
        }
        Binding {
            target: screens
            property: "eclipse"
            value: Kit.Tokens.coronaRim > 0
        }
        CollectionsEclipse {
            id: collectionsEclipse
            screens: screens
            library: library
            clock: clock
            battery: machineBattery.level
            padFamily: program.padFamily
            splashShown: program.splashShown
            bigScreen: program.bigScreen
        }
        ToolsEclipse {
            id: toolsEclipse
            screens: screens
            library: library
            settings: settingsModel
            clock: clock
            battery: machineBattery.level
            padFamily: program.padFamily
            splashShown: program.splashShown
            bigScreen: program.bigScreen
        }
        PageScreen {
            id: pageScreen
            objectName: "gamePage"
            themed: program.bigScreen && (program.themeHost?.pageDrawn ?? false)
            themedBackdrop: program.bigScreen && (program.themeHost?.game ?? false) && pageScreen.page.asking
            screens: screens
            library: library
            platformLibrary: program.platformLibrary
            inHand: program.inHand
            scraperTest: program.scraperTest
            padFamily: program.padFamily
            splashShown: program.splashShown
            bigScreen: program.bigScreen
            onVisibleChanged: if (!visible) program.settleFocus()
            onPlay: (path) => program.play(path)
            onPlayFrom: (path, state) => program.playFrom(path, state)
            onOpenFolder: (path) => folders.open(path)
            onSaid: (words) => program.said(words, true, false)
        }
        HomeCardScreen {
            id: homeCardScreen
            screens: screens
            library: library
            session: player.session
            clock: clock
            gameMode: program.gameMode
            padFamily: program.padFamily
            inHand: program.inHand
            battery: machineBattery.level
            bigScreen: program.bigScreen
            onVisibleChanged: if (!visible) program.settleFocus()
        }
        CheatSearchModel {
            id: cheatSearchModel
            objectName: "cheatSearch"
            session: player.session
            onCheatsSaved: {
                player.session.reloadCheats()
                player.session.refreshFacts()
            }
            onBackRequested: {
                program.cheatSearchOpen = false
                cheatSearchModel.close()
                program.settleFocus()
            }
            onResumeRequested: {
                program.closingFromOverlay = true
                program.cheatSearchOpen = false
                cheatSearchModel.close()
                screens.play()
            }
        }
        Connections {
            target: player.session
            function onRunningChanged() { cheatSearchModel.syncSession() }
            function onGameChanged() { cheatSearchModel.syncSession() }
        }
        PauseScreen {
            id: pauseScreen
            screens: screens
            library: library
            session: player.session
            settings: settingsModel
            padFamily: program.padFamily
            pauseShown: program.pauseShown
            gameShown: program.gameShown
            overlayHidden: program.rewindOverlayOpen || program.cheatSearchOpen || program.bigDebugShown || coreSettingsModel.open || program.closingFromOverlay || settingsModel.typing
            instantClose: program.rewindOverlayOpen || program.cheatSearchOpen || program.bigDebugShown || coreSettingsModel.open || program.closingFromOverlay || settingsModel.typing
            cheatSearchHits: cheatSearchModel.hitCount
            cheatSearchFrozen: cheatSearchModel.frozenCount
            cheatSearchActive: cheatSearchModel.hasSearch
            clock: clock
            battery: machineBattery.level
            bigScreen: program.bigScreen
            onRewindWindowAsked: {
                program.rewindOverlayOpen = true
                program.settleFocus()
            }
            onCheatSearchAsked: {
                cheatSearchModel.open()
                program.cheatSearchOpen = true
                program.settleFocus()
            }
            onSystemDebugAsked: {
                program.debugOpen = true
                program.settleFocus()
            }
            onCoreOptionsAsked: {
                coreSettingsModel.openLive(pauseScreen.pauseModel.system, player.session.activeCore, player.session.game, library.titleOf(player.session.game))
                program.settleFocus()
            }
        }
        Loader {
            id: rewindWindowLoader
            objectName: "rewindWindowLoader"
            active: program.bigScreen && program.pauseShown && program.rewindOverlayOpen
            focus: active
            anchors.fill: parent
            sourceComponent: RewindWindowEclipse {
                pauseModel: pauseScreen.pauseModel
                padFamily: program.padFamily
                onClosed: {
                    pauseScreen.pauseModel.closeRewindWindow()
                    program.rewindOverlayOpen = false
                    program.settleFocus()
                }
            }
        }
        Loader {
            id: cheatSearchLoader
            objectName: "cheatSearchLoader"
            active: program.bigScreen && program.pauseShown && program.cheatSearchOpen
            focus: active
            anchors.fill: parent
            sourceComponent: CheatSearchEclipse {
                searchModel: cheatSearchModel
                padFamily: program.padFamily
            }
        }
        ResumeQuestion {
            id: resumeDialog
            session: player.session
            padFamily: program.padFamily
            library: library
            clock: clock
            battery: machineBattery.level
            bigScreen: program.bigScreen
            onSheetOpenChanged: if (!resumeDialog.sheetOpen) program.settleFocus()
        }
        LaunchQuestion {
            launch: launch
            padFamily: program.padFamily
        }
        // The session's notices (saved, loaded, the screenshot, what failed), at the top right over everything; over running
        // gameplay they are the game's own, so they show (EmuSen_Interface.md §18.6).
        Kit.NoticeModel {
            id: notices
            objectName: "notices"
            gameRunning: program.gameShown
        }
        NoticePresenter {
            id: noticePresenter
            objectName: "noticePresenter"
            active: Kit.Tokens.coronaRim > 0 && notices.shown
            onActionTriggered: (path) => folders.open(path)
        }
        // The theme the settings choose that cannot be shown, said once, after the splash has faded.
        Timer {
            interval: Kit.Tokens.fade
            running: !program.splashShown && program.themeWords.length > 0
            onTriggered: program.said(program.themeWords, true, false)
        }
        Connections {
            target: player.session
            function onNoticeChanged() { program.said(player.session.notice, player.session.noticeAttention, true) }
            // Exit to Library's key over the library: the suspended game again, as Continue plays it.
            function onGameAsked() { screens.resume() }
            // A game stopped: how long it ran is its play time, up to Play time counted up to.
            function onPlayed(path, seconds) { library.played(path, seconds, settingsModel.playHours) }
            function onStartedPlaying(path) { library.started(path) }
        }
        Connections {
            target: player.session
            function onStartedPlaying() { screens.markPlaying() }
            function onResumeAskedChanged() { program.settleFocus() }
        }
        // What failed, from every model that can fail, said where the player is: a game that does not open (over the game),
        // the library unread, a setting, a game's page's change, or Cores; a cleared problem raises nothing (EmuSen_Qt.md §7.9).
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
            target: settingsModel
            function onProblemChanged() { program.said(settingsModel.problem, true, false) }
            function onTestCueAsked(notice) { program.said(notice, false, false) }
        }
        Connections {
            target: settingsModel
            enabled: cues.on
            function onTestCueAsked() { cues.launch() }
        }
        // The pads unread: opening them or a tick failed, said once until they read again (EmuSen_Qt.md §7.7.H5).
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
            // The clock runs from the window's first frame; the worlds, read in milliseconds, are in place long before the row appears.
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
        // A theme's own splash, over Moonrise and faded with it; Moonrise keeps the clock, the skip and the fade (EmuSen_Interface.md §22).
        Item {
            id: splashLayer
            objectName: "splashLayer"
            anchors.fill: parent
            visible: (program.themeHost?.splash ?? false) && program.splash && moonrise.opacity > 0
            opacity: moonrise.opacity
        }
        // A theme's splash that enters Home: the window's clock for it, its skip and its sound, over everything while it shows.
        ThemeSplash {
            id: themeSplash
            objectName: "themeSplash"
            anchors.fill: parent
            host: program.themeHost
            shown: program.splash && program.led
            // What Home shows read: the library, the look, the theme's Home placed, and the settings the sound plays at.
            reading: library.loading || !program.lookSettled || !(program.themeHost?.home ?? false) || !(settingsModel.ready || settingsModel.problem.length > 0)
            platformLibrary: program.platformLibrary
            sounds: program.navigationSounds
            volume: settingsModel.ready ? settingsModel.navigationVolume : 1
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
            enabled: program.debugShortcutReady && !program.bigScreen && !desktopModel.gameShown && desktopModel.view === 3 && desktopModel.searchQuery.length === 0
            sequence: "Escape"
            onActivated: {
                desktopModel.closeDebug()
                program.settleFocus()
            }
        }
        Shortcut {
            enabled: program.debugShortcutReady && !program.bigScreen && desktopModel.gameShown && desktopModel.debugDocked
            sequence: "Escape"
            onActivated: {
                desktopModel.debugDocked = false
                program.settleFocus()
            }
        }
    }
}
