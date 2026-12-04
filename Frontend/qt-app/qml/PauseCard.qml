pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.Models

// The Pause Card over the paused game: the card form drawing PauseModel's pages, the context pane its own drawing in the form's pane box, and what the card asks of the session carried to it (EmuSen_Interface.md §2.8, §18.5, §20; EmuSen_Qt.md §7.1 step 7, §7.3).
MenuCard {
    id: root
    required property LibraryModel library
    required property SessionModel session
    // Settings' one description, whose Game Options ▸ Controllers, Display and Sound pages the card draws (EmuSen_Interface.md §20.3).
    property SettingsModel settings: null
    readonly property alias model: pause
    readonly property bool eclipseMode: Kit.Tokens.coronaRim > 0
    readonly property int coverRow: games.revision >= 0 ? games.rowOf(root.session.game) : -1
    property int cheatSearchHits: 0
    property int cheatSearchFrozen: 0
    property bool cheatSearchActive: false
    signal resumed()
    signal backToLibrary()
    signal cheatsToolAsked()
    signal rewindWindowAsked()
    signal cheatSearchAsked()
    signal systemDebugAsked()
    signal coreOptionsAsked()
    signal shadersAsked()
    // Quit Game answered Yes, and Quit EmuSen.
    signal quitGame()
    signal quitAll()
    eclipse: root.eclipseMode
    pauseDrawer: root.eclipseMode
    quickStrip: pause.quickStrip
    drawerLabels: pause.drawerLabels
    scrimColor: root.eclipseMode ? Qt.alpha(Kit.Tokens.scrim, 0.58) : Kit.Tokens.scrim
    rows: pause
    title: pause.title
    breadcrumb: pause.breadcrumb
    subtitle: pause.subtitle
    badge: pause.badge
    positionLine: pause.positionLine
    current: pause.current
    paneDrawn: pane.model.shown
    paneHeight: pane.contentHeight
    cover: root.coverRow >= 0 ? games.coverAt(root.coverRow) : ""
    help: HelpModel {
        screen: pause.helpScreen
    }
    onOpenChanged: if (root.open) pause.open()
    onChosen: (index) => pause.choose(index)
    onStepped: (index, by, held) => pause.step(index, by, held)
    onFocused: (index) => pause.focusRow(index)
    onBacked: pause.back()
    onActed: (key) => pause.act(key)
    onKeyed: (key) => pause.key(key)
    onQuickStripStepped: (delta) => pause.stepQuickStrip(delta)
    onQuickSlotSaved: (slot) => pause.quickSaveSlot(slot)
    onQuickSlotLoaded: (slot) => pause.quickLoadSlot(slot)
    PauseModel {
        id: pause
        objectName: "pause"
        eclipse: root.eclipseMode
        cheatSearchHits: root.cheatSearchHits
        cheatSearchFrozen: root.cheatSearchFrozen
        cheatSearchActive: root.cheatSearchActive
        game: root.library.titleOf(root.session.game)
        console: root.library.consoleOf(root.session.game)
        facts: root.session.cardFacts
        shelf: root.library.gamesOf(pause.system)
        onResumed: root.resumed()
        onLibrary: root.backToLibrary()
        onSlotChosen: (slot) => root.session.chooseSlot(slot)
        onSpeedChosen: (percent) => root.session.chooseSpeed(percent)
        onSaveAsked: (slot) => root.session.saveState(slot)
        onLoadAsked: (slot) => root.session.loadState(slot)
        onRewindAsked: (frame) => root.session.rewindTo(frame)
        onRestartAsked: root.session.restart()
        onScreenshotAsked: root.session.screenshot()
        onQuitGameAsked: root.quitGame()
        onQuitAsked: root.quitAll()
        onDiscAsked: (index) => root.session.changeDisc(index)
        onInsertAsked: (path) => root.session.insertDisc(path)
        onEjectAsked: root.session.ejectDisc()
        onSwapAsked: root.session.swapPlayers()
        onSettingAsked: (key, value) => root.session.setConsoleSetting(key, value)
        controllers: root.settings ? root.settings.cardControllers : ""
        onControllersAsked: (index, by) => root.settings?.cardAct(index, by)
        onCheatAsked: (index, on) => root.session.switchCheat(index, on)
        onMasterCheatsAsked: (on) => root.session.setMasterCheats(on)
        onApplyCheatsAsked: (enabledJson, master) => root.session.applyCheats(enabledJson, master)
        onCheatsToolAsked: root.cheatsToolAsked()
        onRewindWindowAsked: root.rewindWindowAsked()
        onCheatSearchAsked: root.cheatSearchAsked()
        onSystemDebugAsked: root.systemDebugAsked()
        onCoreOptionsAsked: root.coreOptionsAsked()
        settingsModel: root.settings
        onShadersAsked: root.shadersAsked()
        // Game Options ▸ Display and Sound: Settings' rows for the running console; a display setting stored redraws the paused picture.
        settings: root.settings ? root.settings.cardSettings : ""
        onSettingsPageAsked: (page, system) => root.settings?.cardOpen(page, system)
        onSettingsAsked: (index, by) => {
            if (root.settings?.cardSettingsAct(index, by))
                root.session.readPicture()
        }
        onSettingsBackAsked: root.settings?.cardBack()
    }
    GameModel {
        id: games
        games: root.library.recent
    }
    CardPane {
        id: pane
        anchors.fill: parent
        pane: pause.pane
        eclipse: root.eclipseMode
        unit: Kit.CanvasUnits.designHeight / 1200
        pixelScale: root.pixelScale
    }
}
