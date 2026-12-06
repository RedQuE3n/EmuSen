pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Tool loaders, Eclipse hub overlays, game page, pause/rewind/cheat-search overlays, and launch/resume dialogs.
Item {
    id: layer
    anchors.fill: parent

    component ToolHolder: Item { property string problem }

    required property var program
    required property Screens screens
    required property LibraryModel library
    required property var player
    required property Clock clock
    required property Battery machineBattery
    required property LaunchModel launch
    required property SettingsModel settingsModel
    required property CoreSettingsModel coreSettingsModel
    required property Folders folders

    readonly property alias themesLoader: themesLoader
    readonly property alias coresLoader: coresLoader
    readonly property alias jobsLoader: jobsLoader
    readonly property alias collectionsEclipse: collectionsEclipse
    readonly property alias toolsEclipse: toolsEclipse
    readonly property alias pageScreen: pageScreen
    readonly property alias homeCardScreen: homeCardScreen
    readonly property alias cheatSearchModel: cheatSearchModel
    readonly property alias pauseScreen: pauseScreen
    readonly property alias rewindWindowLoader: rewindWindowLoader
    readonly property alias cheatSearchLoader: cheatSearchLoader
    readonly property alias resumeDialog: resumeDialog

    Loader {
        id: themesLoader
        anchors.fill: parent
        active: layer.screens.shown === Screens.Themes
        focus: active
        onActiveChanged: if (!active) layer.program.settleFocus()
        onLoaded: if (focus) layer.program.settleFocus()
        sourceComponent: Item {
            ThemesScreen {
                objectName: "themes"
                screens: layer.screens
                library: layer.library
                platformLibrary: layer.program.platformLibrary
                catalogUrl: layer.program.themesCatalogUrl
                padFamily: layer.program.padFamily
                splashShown: layer.program.splashShown
                bigScreen: layer.program.bigScreen
                onOpenFolder: (path) => layer.folders.open(path)
                onUsed: (folder) => layer.program.theme = folder
                // Start's choice of an ES-DE theme is released once another look is stored.
                onRestyled: (esde) => layer.program.esdeChosen = layer.program.esdeChosen && esde
            }
        }
    }
    // Cores on the tool screen from Home's place.
    Loader {
        id: coresLoader
        anchors.fill: parent
        active: layer.screens.shown === Screens.Cores
        focus: active && !layer.coreSettingsModel.open
        onActiveChanged: if (!active) layer.program.settleFocus()
        onLoaded: {
            if (focus) layer.program.settleFocus()
            const shown = coresLoader.item as ToolHolder
            if (shown && shown.problem.length > 0) layer.program.said(shown.problem, true, false)
        }
        sourceComponent: ToolHolder {
            problem: coresTool.problem
            ToolScreen {
                id: coresTool
                objectName: "cores"
                kind: ToolModel.Cores
                shownAs: Screens.Cores
                screens: layer.screens
                platformLibrary: layer.program.platformLibrary
                cores: layer.library.cores
                world: layer.program.coresWorld
                padFamily: layer.program.padFamily
                splashShown: layer.program.splashShown
                bigScreen: layer.program.bigScreen
                clock: layer.clock
                battery: layer.machineBattery.level
                consoleCounts: layer.library.loading ? "" : layer.library.settingsFacts("")
                onOpenFolder: (path) => layer.folders.open(path)
                onCoreOptionsAsked: (system, coreName) => layer.coreSettingsModel.openForCore(system, coreName)
                onSaid: (words) => layer.program.said(words, true, false)
            }
        }
    }
    // Job tools on the tool screen: Library Manager, Compressed Discs, Packages, Cheats, and Scraper.
    Loader {
        id: jobsLoader
        anchors.fill: parent
        active: layer.screens.shown === Screens.Tool
        focus: active
        onActiveChanged: if (!active) layer.program.settleFocus()
        onLoaded: {
            if (focus) layer.program.settleFocus()
            const shown = jobsLoader.item as ToolHolder
            if (shown && shown.problem.length > 0) layer.program.said(shown.problem, true, false)
        }
        sourceComponent: ToolHolder {
            problem: jobsTool.problem
            ToolScreen {
                id: jobsTool
                objectName: "jobs"
                kind: ToolModel.Jobs
                shownAs: Screens.Tool
                jobs: layer.screens.tool
                screens: layer.screens
                platformLibrary: layer.program.platformLibrary
                cores: layer.library.cores
                scraperTest: layer.program.scraperTest
                cheatsUrl: layer.program.cheatsUrl
                cheatsGame: layer.screens.cheatsGame
                sessionGame: layer.player.session.running ? layer.player.session.game : ""
                masterCheats: layer.player.session.masterCheats
                clock: layer.clock
                battery: layer.machineBattery.level
                padFamily: layer.program.padFamily
                splashShown: layer.program.splashShown
                bigScreen: layer.program.bigScreen
                onLibraryChanged: layer.library.refresh()
                onCheatsChanged: (path) => {
                    if (layer.player.session.running && layer.player.session.game === path) layer.player.session.reloadCheats()
                }
                onCheatsMasterToggled: (on) => layer.player.session.setMasterCheats(on)
                onOpenFolder: (path) => layer.folders.open(path)
                onCoreOptionsAsked: (system, coreName) => layer.coreSettingsModel.openForCore(system, coreName)
                onSaid: (words) => layer.program.said(words, true, false)
            }
        }
    }
    Binding {
        target: layer.screens
        property: "eclipse"
        value: Kit.Tokens.coronaRim > 0
    }
    CollectionsEclipse {
        id: collectionsEclipse
        screens: layer.screens
        library: layer.library
        clock: layer.clock
        battery: layer.machineBattery.level
        padFamily: layer.program.padFamily
        splashShown: layer.program.splashShown
        bigScreen: layer.program.bigScreen
    }
    ToolsEclipse {
        id: toolsEclipse
        screens: layer.screens
        library: layer.library
        settings: layer.settingsModel
        clock: layer.clock
        battery: layer.machineBattery.level
        padFamily: layer.program.padFamily
        splashShown: layer.program.splashShown
        bigScreen: layer.program.bigScreen
    }
    PageScreen {
        id: pageScreen
        objectName: "gamePage"
        themed: layer.program.bigScreen && (layer.program.themeHost?.pageDrawn ?? false)
        themedBackdrop: layer.program.bigScreen && (layer.program.themeHost?.game ?? false) && pageScreen.page.asking
        screens: layer.screens
        library: layer.library
        platformLibrary: layer.program.platformLibrary
        inHand: layer.program.inHand
        scraperTest: layer.program.scraperTest
        padFamily: layer.program.padFamily
        splashShown: layer.program.splashShown
        bigScreen: layer.program.bigScreen
        onVisibleChanged: if (!visible) layer.program.settleFocus()
        onPlay: (path) => layer.program.play(path)
        onPlayFrom: (path, state) => layer.program.playFrom(path, state)
        onOpenFolder: (path) => layer.folders.open(path)
        onSaid: (words) => layer.program.said(words, true, false)
    }
    HomeCardScreen {
        id: homeCardScreen
        screens: layer.screens
        library: layer.library
        session: layer.player.session
        clock: layer.clock
        gameMode: layer.program.gameMode
        padFamily: layer.program.padFamily
        inHand: layer.program.inHand
        battery: layer.machineBattery.level
        bigScreen: layer.program.bigScreen
        onVisibleChanged: if (!visible) layer.program.settleFocus()
    }
    CheatSearchModel {
        id: cheatSearchModel
        objectName: "cheatSearch"
        session: layer.player.session
        onCheatsSaved: {
            layer.player.session.reloadCheats()
            layer.player.session.refreshFacts()
        }
        onBackRequested: {
            layer.program.cheatSearchOpen = false
            cheatSearchModel.close()
            layer.program.settleFocus()
        }
        onResumeRequested: {
            layer.program.closingFromOverlay = true
            layer.program.cheatSearchOpen = false
            cheatSearchModel.close()
            layer.screens.play()
        }
    }
    Connections {
        target: layer.player.session
        function onRunningChanged() { cheatSearchModel.syncSession() }
        function onGameChanged() { cheatSearchModel.syncSession() }
    }
    PauseScreen {
        id: pauseScreen
        screens: layer.screens
        library: layer.library
        session: layer.player.session
        settings: layer.settingsModel
        padFamily: layer.program.padFamily
        pauseShown: layer.program.pauseShown
        gameShown: layer.program.gameShown
        overlayHidden: layer.program.rewindOverlayOpen || layer.program.cheatSearchOpen || layer.program.bigDebugShown || layer.coreSettingsModel.open || layer.program.closingFromOverlay || layer.settingsModel.typing
        instantClose: layer.program.rewindOverlayOpen || layer.program.cheatSearchOpen || layer.program.bigDebugShown || layer.coreSettingsModel.open || layer.program.closingFromOverlay || layer.settingsModel.typing
        cheatSearchHits: cheatSearchModel.hitCount
        cheatSearchFrozen: cheatSearchModel.frozenCount
        cheatSearchActive: cheatSearchModel.hasSearch
        clock: layer.clock
        battery: layer.machineBattery.level
        bigScreen: layer.program.bigScreen
        onRewindWindowAsked: {
            layer.program.rewindOverlayOpen = true
            layer.program.settleFocus()
        }
        onCheatSearchAsked: {
            cheatSearchModel.open()
            layer.program.cheatSearchOpen = true
            layer.program.settleFocus()
        }
        onSystemDebugAsked: {
            layer.program.debugOpen = true
            layer.program.settleFocus()
        }
        onCoreOptionsAsked: {
            layer.coreSettingsModel.openLive(pauseScreen.pauseModel.system, layer.player.session.activeCore, layer.player.session.game, layer.library.titleOf(layer.player.session.game))
            layer.program.settleFocus()
        }
    }
    Loader {
        id: rewindWindowLoader
        objectName: "rewindWindowLoader"
        active: layer.program.bigScreen && layer.program.pauseShown && layer.program.rewindOverlayOpen
        focus: active
        anchors.fill: parent
        sourceComponent: RewindWindowEclipse {
            pauseModel: pauseScreen.pauseModel
            padFamily: layer.program.padFamily
            onClosed: {
                pauseScreen.pauseModel.closeRewindWindow()
                layer.program.rewindOverlayOpen = false
                layer.program.settleFocus()
            }
        }
    }
    Loader {
        id: cheatSearchLoader
        objectName: "cheatSearchLoader"
        active: layer.program.bigScreen && layer.program.pauseShown && layer.program.cheatSearchOpen
        focus: active
        anchors.fill: parent
        sourceComponent: CheatSearchEclipse {
            searchModel: cheatSearchModel
            padFamily: layer.program.padFamily
        }
    }
    ResumeQuestion {
        id: resumeDialog
        session: layer.player.session
        padFamily: layer.program.padFamily
        library: layer.library
        clock: layer.clock
        battery: layer.machineBattery.level
        bigScreen: layer.program.bigScreen
        onSheetOpenChanged: if (!resumeDialog.sheetOpen) layer.program.settleFocus()
    }
    LaunchQuestion {
        launch: layer.launch
        padFamily: layer.program.padFamily
    }
}
