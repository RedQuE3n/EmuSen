pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.Endymion
import EmuSen.App
import EmuSen.Esde as Esde

// Chosen theme host, ES-DE view with cue wiring, and search/list card screens.
Item {
    id: layer
    anchors.fill: parent

    required property var program
    required property Screens screens
    required property LibraryModel library
    required property var player
    required property GameModel games
    required property Clock clock
    required property Battery machineBattery
    required property PadReader pads
    required property LaunchModel launch
    required property ThemeHost referenceHost
    required property SettingsModel settingsModel
    required property CoreSettingsModel coreSettingsModel
    required property PageScreen pageScreen
    required property DesktopModel desktopModel
    required property ThemesModel desktopThemesModel
    required property ToolsHubModel desktopToolsModel
    required property CollectionsEclipseModel desktopCollectionsModel
    required property Item splashLayer
    required property ThemeSplash themeSplash
    required property Kit.NoticeModel notices

    readonly property alias chosenTheme: chosenTheme
    readonly property alias esdeLoader: esdeLoader
    readonly property alias cues: cues

    // Chosen EmuSen theme over the reference where provided; instantiated only when non-reference is chosen.
    Loader {
        id: chosenTheme
        objectName: "chosenTheme"
        anchors.fill: parent
        active: layer.program.theme.length > 0 && layer.program.theme !== BuiltInThemes.reference && (!layer.program.esdeLook || !layer.program.bigScreen)
        focus: layer.program.themeHost?.takesFocus ?? false
        onFocusChanged: layer.program.settleFocus()
        onActiveChanged: if (!active) layer.program.settleFocus()
        sourceComponent: ThemeHost {
            objectName: "theme"
            visible: (((!layer.program.gameShown && !(!layer.program.bigScreen && layer.program.pauseShown)) || (!layer.program.bigScreen && (layer.program.themeHost?.desktopPlaying ?? false))) && !layer.program.desktopOverlayShown) && !layer.program.bigDebugShown
            bigScreen: layer.program.bigScreen
            desktopView: layer.desktopModel.view
            desktopGameShown: layer.program.gameShown || layer.program.pauseShown
            desktopPlayingInputs: !layer.program.bigScreen && layer.desktopModel.drawerOpen && !layer.program.desktopOverlayShown
            onBigScreenRequested: (big) => layer.program.bigScreen = big
            onDesktopDoorRequested: (name) => layer.screens.openDesktopDoor(name)
            onDesktopLibraryRequested: {
                layer.player.session.pause()
                layer.screens.library()
            }
            onDesktopShadersRequested: {
                if (layer.desktopModel.gameShown) {
                    layer.player.session.pause()
                    layer.screens.library()
                }
                layer.desktopModel.view = 2
            }
            onDesktopDebugRequested: layer.screens.library()
            onSplashSkipped: layer.themeSplash.skipAsked()
            onFreshPlayed: (path) => layer.program.playFresh(path)
            onConsoleStarted: (key) => layer.program.startConsoleFlow(key)
            onToolRequested: (key) => layer.screens.openTool(key)
            onFullScreenToggleRequested: layer.program.applyFullScreenToggle()
            // Loaded once the host is whole so its connections hear the new engine and feed live models.
            folder: chosenTheme.status === Loader.Ready ? layer.program.theme : ""
            coverStores: layer.program.coverStores
            screens: layer.screens
            library: layer.library
            session: layer.player.session
            clock: layer.clock
            battery: layer.machineBattery.level
            charging: layer.machineBattery.charging
            grid: layer.games
            picture: layer.player.picture
            controllers: layer.pads.connected
            family: layer.program.padFamily
            reducedMotion: layer.program.reducedMotion
            variant: Kit.Tokens.variant
            tone: Kit.Tokens.tone
            swap: Kit.PadRouter.swapAcceptBack
            inputs: !layer.program.splashShown && !layer.program.desktopOverlayShown && !layer.launch.marqueeShown && !layer.settingsModel.savesShown && !layer.coreSettingsModel.open
            splashShown: layer.program.splashShown
            splashLayer: layer.splashLayer
            splashLeading: layer.program.led && layer.program.splashShown
            splashTime: layer.themeSplash.time
            splashEase: layer.themeSplash.ease
            splashMoonrise: layer.program.splashMoonrise
            settingsModel: layer.settingsModel
            pageModel: layer.pageScreen.page
            desktopModel: layer.desktopModel
            themesModel: layer.desktopThemesModel
            toolsModel: layer.desktopToolsModel
            collectionsModel: layer.desktopCollectionsModel
            onPlayed: (path) => layer.program.play(path)
            onFavourite: (path) => layer.library.toggleFavourite(path)
            onResumed: layer.screens.resume()
            onBacked: layer.screens.shown === Screens.Consoles ? layer.screens.back() : layer.games.back()
            onFocused: (game) => {
                layer.program.inHand = game
                // Home's games are in hand too, and leave the grid's focus where it was.
                if (layer.screens.shown !== Screens.Home && layer.games.rowOf(game) >= 0)
                    layer.games.focused = layer.games.rowOf(game)
            }
        }
    }
    // Chosen theme token overrides on the program's engine for Settings, cards, page, tools, and notices.
    ThemeStyle {
        id: themeStyle
        objectName: "themeStyle"
        host: layer.program.themeHost?.host ?? null
        bigScreen: layer.program.bigScreen
    }
    Connections {
        target: layer.program.themeHost?.host ?? null
        function onGenerationChanged() { themeStyle.restyle() }
    }
    // ES-DE theme view kept under cards and active gameplay so the library restores where it was left.
    Loader {
        id: esdeLoader
        objectName: "esde"
        property bool backdrop: layer.screens.shown !== Screens.Esde
        anchors.fill: parent
        enabled: !esdeLoader.backdrop
        active: layer.program.esdeWanted
        visible: layer.program.bigScreen && layer.program.esdeLook && !layer.program.gameShown && !layer.program.pauseShown
        focus: layer.program.bigScreen && layer.program.esdeLook && layer.screens.shown === Screens.Esde && !layer.program.splashShown
        onFocusChanged: layer.program.settleFocus()
        onLoaded: layer.program.settleFocus()
        onActiveChanged: if (!active) layer.program.settleFocus()
        sourceComponent: Esde.View {
            settings: layer.library.esdeSettings
            shelves: layer.library.esdeShelves
            media: layer.library.esdeMedia
            presence: layer.library.esdePresence
            family: layer.program.padFamily
            menuOpen: esdeLoader.backdrop
        }
    }
    // Pump the pad router while the ES-DE view holds focus, matching Frame's cadence.
    Timer {
        interval: 8
        repeat: true
        running: esdeLoader.activeFocus && Kit.PadRouter.clockRunning && Kit.PadRouter.pending
        onTriggered: Kit.PadRouter.pump()
    }
    Connections {
        target: layer.program.esdeView?.scene ?? null
        function onPlayed(path) { layer.program.play(path) }
        function onFavourite(path) { layer.library.toggleFavourite(path) }
        function onMenu() { layer.screens.home() }
        function onOptions() { layer.screens.list() }
        function onCued(name) { cues.play(name, layer.program.esdeView.scene.view) }
    }
    Connections {
        target: layer.program.esdeView?.scene ?? null
        function onPlayed(path) { cues.launch() }
        function onFavourite(path) { cues.favourite() }
    }
    // Theme navigation cues through Endymion's interface player; created only for ES-DE themes.
    EsdeCues {
        id: cues
        objectName: "cues"
        platformLibrary: layer.program.esdeWanted ? layer.program.platformLibrary : ""
        sounds: layer.program.esdeView?.scene.sounds ?? ""
        on: layer.program.navigationSounds
    }
    Binding {
        target: cues
        property: "volume"
        value: layer.settingsModel.navigationVolume
        when: layer.settingsModel.ready
    }
    Timer {
        interval: Kit.Tokens.fade
        running: !layer.program.splashShown && layer.program.esdeLook && cues.problem.length > 0
        onTriggered: layer.notices.raise(cues.problem, true, false)
    }
    Timer {
        interval: Kit.Tokens.fade
        running: !layer.program.splashShown && layer.program.esdeWanted && (layer.program.esdeView?.scene.problem.length ?? 0) > 0
        onTriggered: layer.program.said(layer.program.esdeView.scene.problem, true, false)
    }
    SearchScreen {
        screens: layer.screens
        games: layer.games
        host: layer.referenceHost
        padFamily: layer.program.padFamily
        gameShown: layer.program.gameShown
        splashShown: layer.program.splashShown
        bigScreen: layer.program.bigScreen
        clock: layer.clock
        battery: layer.machineBattery.level
        library: layer.library
    }
    ListCardScreen {
        screens: layer.screens
        library: layer.library
        games: layer.games
        padFamily: layer.program.padFamily
        esdeLook: layer.program.esdeLook
        esdeView: layer.program.esdeView
        bigScreen: layer.program.bigScreen
        clock: layer.clock
        battery: layer.machineBattery.level
    }
}
