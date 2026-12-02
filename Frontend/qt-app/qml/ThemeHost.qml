pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.ThemeHost as Host
import EmuSen.App

// One EmuSen theme: its engine, sandboxed, one slot for each screen it may provide, and the feed that hands the engine the program's models and carries its Actions back (EmuSen_Qt.md §3.5). The window holds two: the reference theme, and the theme the player chose over it.
Item {
    id: themed
    property alias folder: host.folder
    property alias coverStores: host.coverStores
    required property Screens screens
    required property LibraryModel library
    required property SessionModel session
    required property Clock clock
    // The grid's games as the program holds them: the section shown, sorted, narrowed and searched.
    required property GameModel grid
    // The item the game's picture is drawn in, for Continue.
    property Item picture
    // The window's Settings and game page models, for a theme that draws either screen; none, and neither slot is made.
    property SettingsModel settingsModel: null
    property GamePageModel pageModel: null
    property DesktopModel desktopModel: null
    property ThemesModel themesModel: null
    property ToolsHubModel toolsModel: null
    property CollectionsEclipseModel collectionsModel: null
    property alias controllers: feed.controllers
    property alias family: feed.family
    // The machine's battery, -1 for none, and whether it charges, as the window's Battery reads them.
    property alias battery: feed.battery
    property alias charging: feed.charging
    property alias reducedMotion: feed.reducedMotion
    property alias swap: feed.swap
    property int variant: Kit.Tokens.variant
    property string tone: Kit.Tokens.tone
    // Whether a shown screen takes the keys: not while the splash holds them.
    property bool inputs: true
    // Whether each role's slot is made: the reference's only where the chosen theme does not draw that role.
    property bool homeWanted: true
    property bool consolesWanted: true
    property bool gamesWanted: true
    property bool bigScreen: true
    property int desktopView: 0
    property bool desktopGameShown: false
    property bool desktopLibraryWanted: true
    property bool desktopTableWanted: true
    property bool desktopPlayingWanted: true
    property bool desktopSettingsWanted: true
    property bool desktopPlayingInputs: false
    property bool splashShown: false
    // Where the splash's slot is drawn: over Moonrise, which keeps the splash's clock, its skip and its fade (EmuSen_Interface.md §22).
    property Item splashLayer: themed
    // A splash that enters Home on the window's clock: whether it is shown, and its time in ms, which the theme's `Splash` reads (EmuSen_Qt.md §3.5.3).
    property bool splashLeading: false
    property real splashTime: 0
    // From 1.10: the hand-over's length in ms after Home whole, the theme's `Splash.ease`.
    property real splashEase: 0
    property alias splashMoonrise: feed.splashMoonrise
    // The quick menu over a screen, and the screen under it, drawn as its backdrop.
    readonly property bool cardOver: themed.screens.shown === Screens.HomeCard
    readonly property int cardUnder: themed.screens.homeCardOrigin
    readonly property bool searching: themed.screens.shown === Screens.Search || themed.screens.shown === Screens.SearchGrid || (themed.cardOver && (themed.cardUnder === Screens.Search || themed.cardUnder === Screens.SearchGrid))
    readonly property bool typing: themed.screens.shown === Screens.Search
    readonly property bool listOpen: themed.screens.shown === Screens.List
    readonly property bool home: homeSlot.themed
    readonly property bool consoles: consolesSlot.themed
    readonly property bool games: gamesSlot.themed
    readonly property bool splash: splashSlot.themed
    readonly property bool settings: settingsSlot.themed
    readonly property bool game: gameSlot.themed
    readonly property bool desktopLibrary: desktopLibrarySlot.themed
    readonly property bool desktopTable: desktopTableSlot.themed
    readonly property bool desktopPlaying: desktopPlayingSlot.themed
    readonly property bool desktopSettings: desktopSettingsSlot.themed
    readonly property bool hasDesktopFace: host.ready && !host.failed && host.hasDesktopFace()
    // The theme draws the game's page as it stands: its screen is placed and names the tab shown, or names none (1.13).
    readonly property bool pageDrawn: gameSlot.themed && (themed.pageModel?.themeDraws ?? true)
    readonly property alias failed: host.failed
    readonly property alias warnings: host.warnings
    readonly property alias host: host
    readonly property alias feed: feed
    // Whether one of the theme's screens holds the focus, so the pad's presses go to the theme's engine.
    readonly property bool holdsFocus: homeSlot.activeFocus || consolesSlot.activeFocus || gamesSlot.activeFocus || settingsSlot.activeFocus || gameSlot.activeFocus || desktopLibrarySlot.activeFocus || desktopTableSlot.activeFocus || desktopPlayingSlot.activeFocus || desktopSettingsSlot.activeFocus
    // Whether one of its screens is to take the keys, for a host made inside a focus scope (the window's Loader).
    readonly property bool takesFocus: homeSlot.focus || consolesSlot.focus || gamesSlot.focus || splashSlot.focus || settingsSlot.focus || gameSlot.focus || desktopLibrarySlot.focus || desktopTableSlot.focus || desktopPlayingSlot.focus || desktopSettingsSlot.focus
    // The Home screen placed, read as a theme's ThemeScreen (its engine's type, so not named here).
    readonly property var homeScreen: homeSlot.placed ? (homeSlot.item as Placing)?.screen.children[0] ?? null : null
    // The splash placed, read as a theme's ThemeScreen; from 1.10 one that enters Home leads the start, with no Moonrise under it.
    readonly property var splashScreen: splashSlot.placed ? (splashSlot.item as Placing)?.screen.children[0] ?? null : null
    // The game's page placed, read as a theme's ThemeScreen, whose pageSections the page's model hears (1.13).
    readonly property var gameScreen: gameSlot.placed ? (gameSlot.item as Placing)?.screen.children[0] ?? null : null
    // The games screen placed, read as a theme's ThemeScreen, whose preview stage the host's clip is drawn over.
    readonly property var gamesScreen: gamesSlot.placed ? (gamesSlot.item as Placing)?.screen.children[0] ?? null : null
    readonly property bool leads: themed.splash && (themed.splashScreen?.entersHome ?? false)
    readonly property bool splashComing: themed.bigScreen && themed.splashShown && host.ready && !host.failed && host.provides(Host.ThemeHost.Splash) && !themed.splash
    signal played(string path)
    signal resumed()
    signal backed()
    signal focused(string game)
    signal favourite(string game)
    signal bigScreenRequested(bool bigScreen)
    signal desktopDoorRequested(string key)
    signal desktopLibraryRequested()
    signal desktopShadersRequested()
    signal desktopDebugRequested()
    signal splashSkipped()
    signal freshPlayed(string path)
    signal consoleStarted(string key)
    signal toolRequested(string key)
    signal fullScreenToggleRequested()
    signal focusActiveSlot()
    onFocusActiveSlot: {
        if (desktopLibrarySlot.focus) desktopLibrarySlot.forceActiveFocus()
        else if (desktopTableSlot.focus) desktopTableSlot.forceActiveFocus()
        else if (desktopPlayingSlot.focus) desktopPlayingSlot.forceActiveFocus()
        else if (desktopSettingsSlot.focus) desktopSettingsSlot.forceActiveFocus()
        else if (homeSlot.focus) homeSlot.forceActiveFocus()
        else if (consolesSlot.focus) consolesSlot.forceActiveFocus()
        else if (gamesSlot.focus) gamesSlot.forceActiveFocus()
        else if (settingsSlot.focus) settingsSlot.forceActiveFocus()
        else if (gameSlot.focus) gameSlot.forceActiveFocus()
    }
    // What a slot holds: the scope the theme's screen is made in, out of the window's items while not shown, so a forceActiveFocus
    // in it climbs no scope of the window's, the slot's included, and takes no focus from the screen shown (EmuSen_Qt.md §3.5.2).
    component Placing: Item {
        id: placing
        property bool shown: false
        readonly property FocusScope screen: scope
        FocusScope {
            id: scope
            parent: placing.shown ? placing : null
            // Without a parent an item is visible by its own flag alone, and a screen's animations bound to it would run on.
            visible: placing.shown
            width: placing.width
            height: placing.height
            focus: true
        }
    }
    // One screen of the theme: a slot made while the theme provides its role, the screen created into it in the theme's own engine.
    component Slot: Loader {
        id: slot
        required property int role
        required property Host.ThemeHost host
        property bool inputs: true
        property bool shown: false
        // Whether the slot is made at all: the splash's only while the splash is shown, so it does not run on after.
        property bool wanted: true
        property bool placed: false
        // Under a card the screen is drawn and nothing on it is reached: a backdrop to the gate, as the rules read it.
        property bool backdrop: false
        // The theme's screen is in place and the theme has not failed; else the reference draws this role.
        readonly property bool themed: slot.active && slot.status === Loader.Ready && slot.placed && !slot.host.failed
        anchors.fill: parent
        // Under a card nothing on the screen is reached.
        enabled: !slot.backdrop
        active: slot.wanted && slot.host.ready && slot.host.provides(slot.role)
        visible: slot.shown && slot.themed
        focus: slot.visible && slot.inputs
        sourceComponent: Placing {
            shown: slot.shown
        }
        onLoaded: slot.placed = slot.host.place(slot.role, (slot.item as Placing).screen)
    }
    Host.ThemeHost {
        id: host
        objectName: "host." + themed.objectName
    }
    ThemeFeed {
        id: feed
        objectName: "feed." + themed.objectName
        host: host
        bigScreen: themed.bigScreen
        variant: themed.variant
        tone: themed.tone
        clock: themed.clock.time
        shortTime: themed.clock.shortTime
        now: themed.clock.now
        settingsShown: settingsSlot.shown || desktopSettingsSlot.shown
        pageShown: gameSlot.shown || desktopPlayingSlot.shown
        shownSection: themed.screens.section
        splashShown: themed.splashLeading
        splashTime: themed.splashTime
        splashEase: themed.splashEase
        onPlayed: (game) => themed.played(game)
        onResumed: themed.resumed()
        onPlaceChosen: (index) => themed.screens.place(index)
        onOpened: (key) => themed.screens.open(key)
        onSectionOpened: (key) => themed.screens.openSection(key)
        onBacked: themed.backed()
        onActed: (key) => themed.screens.act(key)
        onListed: (key) => themed.grid.focused = themed.grid.listAct(key)
        onFocused: (game) => themed.focused(game)
        onFavourite: (game) => themed.favourite(game)
        onSelected: (index) => themed.library.select(index)
        onBigScreenRequested: (bigScreen) => themed.bigScreenRequested(bigScreen)
        onDesktopDoorRequested: (key) => themed.desktopDoorRequested(key)
        onDesktopLibraryRequested: themed.desktopLibraryRequested()
        onDesktopShadersRequested: themed.desktopShadersRequested()
        onDesktopDebugRequested: themed.desktopDebugRequested()
        onSplashSkipped: themed.splashSkipped()
        onFreshPlayed: (game) => themed.freshPlayed(game)
        onConsoleStarted: (key) => themed.consoleStarted(key)
        onToolRequested: (key) => themed.toolRequested(key)
        onFullScreenToggleRequested: themed.fullScreenToggleRequested()
    }
    // A new engine is fed everything the feed holds, and the models as they stand, since a host made at run time (the
    // Themes tab's Use) has held nothing yet; each feed after is the one model that changed.
    Connections {
        target: host
        function onGenerationChanged() { feed.attach() }
    }
    Connections {
        target: host
        function onGenerationChanged() { feed.showLibrary(themed.library) }
    }
    Connections {
        target: host
        function onGenerationChanged() { feed.showSession(themed.session.game, themed.session.running, themed.clock.pausedAt(), themed.picture) }
    }
    Connections {
        target: host
        function onGenerationChanged() { feed.showBrowse(themed.grid, themed.screens.key, themed.searching, themed.typing, themed.listOpen) }
    }
    Connections {
        target: host
        function onGenerationChanged() { feed.showSettings(themed.settingsModel) }
    }
    Connections {
        target: host
        function onGenerationChanged() { feed.showPage(themed.pageModel) }
    }
    Connections {
        target: host
        function onGenerationChanged() { feed.showDesktop(themed.desktopModel) }
    }
    Connections {
        target: host
        function onGenerationChanged() { feed.showThemes(themed.themesModel) }
    }
    Connections {
        target: host
        function onGenerationChanged() { feed.showTools(themed.toolsModel) }
    }
    Connections {
        target: host
        function onGenerationChanged() { feed.showCollections(themed.collectionsModel) }
    }
    Connections {
        target: host
        function onGenerationChanged() { feed.showSessionLive(themed.session) }
    }
    Connections {
        target: themed.desktopModel
        function onConsolesJsonChanged() { feed.showDesktop(themed.desktopModel) }
        function onGamesJsonChanged() { feed.showDesktop(themed.desktopModel) }
        function onInspectorJsonChanged() { feed.showDesktop(themed.desktopModel) }
        function onPlayingJsonChanged() { feed.showDesktop(themed.desktopModel) }
        function onSettingsJsonChanged() { feed.showDesktop(themed.desktopModel) }
        function onStatusTextChanged() { feed.showDesktop(themed.desktopModel) }
        function onViewChanged() { feed.showDesktop(themed.desktopModel) }
        function onSidebarOpenChanged() { feed.showDesktop(themed.desktopModel) }
        function onInspectorOpenChanged() { feed.showDesktop(themed.desktopModel) }
        function onDrawerOpenChanged() { feed.showDesktop(themed.desktopModel) }
        function onDrawerTabChanged() { feed.showDesktop(themed.desktopModel) }
        function onConsoleKeyChanged() { feed.showDesktop(themed.desktopModel) }
        function onFilterKeyChanged() { feed.showDesktop(themed.desktopModel) }
        function onSearchQueryChanged() { feed.showDesktop(themed.desktopModel) }
        function onConsoleFilterChanged() { feed.showDesktop(themed.desktopModel) }
        function onConsoleScopeChanged() { feed.showDesktop(themed.desktopModel) }
        function onSortIndexChanged() { feed.showDesktop(themed.desktopModel) }
        function onSortAscendingChanged() { feed.showDesktop(themed.desktopModel) }
        function onSelectedKeyChanged() { feed.showDesktop(themed.desktopModel) }
        function onMarkedKeysChanged() { feed.showDesktop(themed.desktopModel) }
        function onSettingsFilterChanged() { feed.showDesktop(themed.desktopModel) }
        function onSettingsModifiedOnlyChanged() { feed.showDesktop(themed.desktopModel) }
        function onSettingsToolIndexChanged() { feed.showDesktop(themed.desktopModel) }
        function onFullScreenChanged() { feed.showDesktop(themed.desktopModel) }
    }
    Connections {
        target: themed.session
        function onRunningChanged() { feed.showSessionLive(themed.session) }
        function onPausedChanged() { feed.showSessionLive(themed.session) }
        function onFpsWordsChanged() { feed.showSessionLive(themed.session) }
        function onStatusChanged() { feed.showSessionLive(themed.session) }
        function onSlotChanged() { feed.showSessionLive(themed.session) }
        function onSpeedChanged() { feed.showSessionLive(themed.session) }
        function onMasterCheatsChanged() { feed.showSessionLive(themed.session) }
        function onCardFactsChanged() { feed.showSessionLive(themed.session) }
        function onSoundVolumeChanged() { feed.showSessionLive(themed.session) }
        function onResumeAskedChanged() { feed.showSessionLive(themed.session) }
    }
    Connections {
        target: themed.themesModel
        function onModelReset() { feed.showThemes(themed.themesModel) }
        function onDataChanged() { feed.showThemes(themed.themesModel) }
        function onFocusedChanged() { feed.showThemes(themed.themesModel) }
        function onKindChanged() { feed.showThemes(themed.themesModel) }
        function onChosenChanged() { feed.showThemes(themed.themesModel) }
        function onWordsChanged() { feed.showThemes(themed.themesModel) }
        function onNameChanged() { feed.showThemes(themed.themesModel) }
        function onLineChanged() { feed.showThemes(themed.themesModel) }
        function onPreviewChanged() { feed.showThemes(themed.themesModel) }
        function onFindingsChanged() { feed.showThemes(themed.themesModel) }
        function onUsableChanged() { feed.showThemes(themed.themesModel) }
        function onHelpChanged() { feed.showThemes(themed.themesModel) }
    }
    Connections {
        target: themed.toolsModel
        function onViewChanged() { feed.showTools(themed.toolsModel) }
        function onFocusedChanged() { feed.showTools(themed.toolsModel) }
    }
    Connections {
        target: themed.collectionsModel
        function onViewChanged() { feed.showCollections(themed.collectionsModel) }
        function onCardsJsonChanged() { feed.showCollections(themed.collectionsModel) }
        function onFocusedChanged() { feed.showCollections(themed.collectionsModel) }
    }
    // Each change of Settings' or the page's model, which the feed queues, so the changes of one press feed once.
    Connections {
        target: themed.settingsModel
        function onRowsInserted() { feed.showSettings(themed.settingsModel) }
        function onRowsRemoved() { feed.showSettings(themed.settingsModel) }
        function onDataChanged() { feed.showSettings(themed.settingsModel) }
        function onModelReset() { feed.showSettings(themed.settingsModel) }
        function onSectionChanged() { feed.showSettings(themed.settingsModel) }
        function onTrailChanged() { feed.showSettings(themed.settingsModel) }
        function onFocusedChanged() { feed.showSettings(themed.settingsModel) }
        function onHelpChanged() { feed.showSettings(themed.settingsModel) }
        function onSentenceChanged() { feed.showSettings(themed.settingsModel) }
        function onPaneLinesChanged() { feed.showSettings(themed.settingsModel) }
        function onPaneMutedChanged() { feed.showSettings(themed.settingsModel) }
        function onPreviewChanged() { feed.showSettings(themed.settingsModel) }
        function onCaptionChanged() { feed.showSettings(themed.settingsModel) }
        function onMeterChanged() { feed.showSettings(themed.settingsModel) }
        function onSamplesChanged() { feed.showSettings(themed.settingsModel) }
    }
    Connections {
        target: themed.pageModel
        function onDataChanged() { feed.showPage(themed.pageModel) }
        function onModelReset() { feed.showPage(themed.pageModel) }
        function onReadyChanged() { feed.showPage(themed.pageModel) }
        function onTitleChanged() { feed.showPage(themed.pageModel) }
        function onFactsChanged() { feed.showPage(themed.pageModel) }
        function onCoverChanged() { feed.showPage(themed.pageModel) }
        function onHeroChanged() { feed.showPage(themed.pageModel) }
        function onClipChanged() { feed.showPage(themed.pageModel) }
        function onSectionChanged() { feed.showPage(themed.pageModel) }
        function onShowsChanged() { feed.showPage(themed.pageModel) }
        function onWordsChanged() { feed.showPage(themed.pageModel) }
        function onPictureChanged() { feed.showPage(themed.pageModel) }
        function onActionsChanged() { feed.showPage(themed.pageModel) }
        function onHelpChanged() { feed.showPage(themed.pageModel) }
        function onCoverArtChanged() { feed.showPage(themed.pageModel) }
        function onAskingChanged() { feed.showPage(themed.pageModel) }
        function onQuestionTitleChanged() { feed.showPage(themed.pageModel) }
        function onFocusMoved() { feed.showPage(themed.pageModel) }
        function onViewingChanged() { feed.showPage(themed.pageModel) }
        function onViewKindChanged() { feed.showPage(themed.pageModel) }
        function onViewSourceChanged() { feed.showPage(themed.pageModel) }
        function onViewManualChanged() { feed.showPage(themed.pageModel) }
        function onViewCaptionChanged() { feed.showPage(themed.pageModel) }
        function onViewPageChanged() { feed.showPage(themed.pageModel) }
        function onViewZoomChanged() { feed.showPage(themed.pageModel) }
        function onViewPanXChanged() { feed.showPage(themed.pageModel) }
        function onViewPanYChanged() { feed.showPage(themed.pageModel) }
        function onViewHelpChanged() { feed.showPage(themed.pageModel) }
        function onThemeDrawsChanged() { feed.showPage(themed.pageModel) }
    }
    Connections {
        target: themed.library
        function onLoadingChanged() { feed.showLibrary(themed.library) }
        function onHomeLinesChanged() { feed.showLibrary(themed.library) }
    }
    Connections {
        target: themed.session
        function onRunningChanged() { feed.showSession(themed.session.game, themed.session.running, themed.clock.pausedAt(), themed.picture) }
        function onGameChanged() { feed.showSession(themed.session.game, themed.session.running, themed.clock.pausedAt(), themed.picture) }
    }
    Connections {
        target: themed.clock
        function onPausedChanged() { feed.showSession(themed.session.game, themed.session.running, themed.clock.pausedAt(), themed.picture) }
    }
    Connections {
        target: themed.grid
        function onRevisionChanged() { feed.showBrowse(themed.grid, themed.screens.key, themed.searching, themed.typing, themed.listOpen) }
        function onFocusedChanged() { feed.showBrowse(themed.grid, themed.screens.key, themed.searching, themed.typing, themed.listOpen) }
        function onCountLineChanged() { feed.showBrowse(themed.grid, themed.screens.key, themed.searching, themed.typing, themed.listOpen) }
        function onSearchChanged() { feed.showBrowse(themed.grid, themed.screens.key, themed.searching, themed.typing, themed.listOpen) }
    }
    Connections {
        target: themed.screens
        function onShownChanged() { feed.showBrowse(themed.grid, themed.screens.key, themed.searching, themed.typing, themed.listOpen) }
        function onKeyChanged() { feed.showBrowse(themed.grid, themed.screens.key, themed.searching, themed.typing, themed.listOpen) }
    }
    // Trusted host video stage behind Home's opaque backdrop, feeding Library.previewFrame without QtMultimedia in themes.
    Loader {
        id: homeClipStage
        objectName: "themeHomeClipStage"
        z: -1
        x: 0
        y: 0
        width: 640
        height: 360
        active: themed.bigScreen && homeSlot.shown && !themed.cardOver && !Kit.Tokens.reducedMotion && (themed.homeScreen?.previewClipActive ?? false) && (themed.homeScreen?.previewClipSource?.length ?? 0) > 0
        sourceComponent: HomeClipStage {
            source: themed.homeScreen?.previewClipSource ?? ""
            muted: themed.homeScreen?.previewMuted ?? true
            onStageChanged: (frame, showing, position, duration) => feed.showHomePreview(frame, showing, position, duration)
        }
        onActiveChanged: {
            if (!homeClipStage.active)
                feed.showHomePreview(null, false, 0, 0)
        }
    }
    Slot {
        id: homeSlot
        objectName: "home." + themed.objectName
        role: Host.ThemeHost.Home
        host: host
        wanted: themed.homeWanted
        inputs: themed.inputs && themed.screens.shown === Screens.Home
        backdrop: themed.cardOver && themed.cardUnder === Screens.Home
        shown: themed.bigScreen && (themed.screens.shown === Screens.Home || (themed.cardOver && themed.cardUnder === Screens.Home))
    }
    Slot {
        id: consolesSlot
        objectName: "consoles." + themed.objectName
        role: Host.ThemeHost.Consoles
        host: host
        wanted: themed.consolesWanted
        inputs: themed.inputs && !themed.cardOver
        backdrop: themed.cardOver && themed.cardUnder === Screens.Consoles
        shown: themed.bigScreen && (themed.screens.shown === Screens.Consoles || (themed.cardOver && themed.cardUnder === Screens.Consoles))
    }
    Slot {
        id: gamesSlot
        objectName: "games." + themed.objectName
        role: Host.ThemeHost.Games
        host: host
        wanted: themed.gamesWanted
        // The search's keyboard and the List card hold the keys over it while they are open; under the card nothing on it is reached.
        inputs: themed.inputs && !themed.typing && !themed.listOpen && !themed.cardOver
        backdrop: themed.listOpen || (themed.cardOver && (themed.cardUnder === Screens.Grid || themed.searching))
        shown: themed.bigScreen && (themed.screens.shown === Screens.Grid || themed.listOpen || themed.searching || (themed.cardOver && themed.cardUnder === Screens.Grid))
    }
    // Trusted host stage for the games screen's gameplay preview: keeps QtMultimedia out of the theme sandbox.
    Loader {
        id: gamesClipStage
        objectName: "themeGamesClipStage"
        anchors.fill: parent
        active: themed.bigScreen && gamesSlot.shown && !themed.listOpen && !themed.searching && !themed.cardOver && !(themed.screens.shown === Screens.Page) && (themed.gamesScreen?.previewClipActive ?? false) && (themed.gamesScreen?.previewClipSource?.length ?? 0) > 0 && (themed.gamesScreen?.previewStageW ?? 0) > 0 && (themed.gamesScreen?.previewStageH ?? 0) > 0
        sourceComponent: Item {
            Item {
                enabled: false
                x: themed.gamesScreen?.previewStageX ?? 0
                y: themed.gamesScreen?.previewStageY ?? 0
                width: themed.gamesScreen?.previewStageW ?? 0
                height: themed.gamesScreen?.previewStageH ?? 0
                clip: true
                Kit.VideoTile {
                    objectName: "themeGamesClip"
                    anchors.fill: parent
                    source: themed.gamesScreen?.previewClipSource ?? ""
                    still: themed.gamesScreen?.previewStillSource ?? ""
                    playing: true
                    muted: themed.gamesScreen?.previewMuted ?? true
                    fillMode: Image.PreserveAspectCrop
                    delay: 350
                }
            }
        }
    }
    Slot {
        id: settingsSlot
        objectName: "settings." + themed.objectName
        role: Host.ThemeHost.Settings
        host: host
        wanted: themed.settingsModel !== null
        inputs: themed.inputs && !themed.cardOver && !(themed.settingsModel?.listening ?? false) && !(themed.settingsModel?.typing ?? false) && !(themed.settingsModel?.bindingsShown ?? false) && !(themed.settingsModel?.shadersShown ?? false)
        backdrop: themed.cardOver && themed.cardUnder === Screens.Settings
        shown: themed.bigScreen && (themed.screens.shown === Screens.Settings || (themed.cardOver && themed.cardUnder === Screens.Settings)) && !(themed.settingsModel?.bindingsShown ?? false) && !(themed.settingsModel?.shadersShown ?? false)
    }
    // Trusted host stage for themed Media Viewer clips: keeps QtMultimedia out of the theme sandbox.
    Loader {
        id: viewerClipStage
        objectName: "themeViewerClipStage"
        anchors.fill: parent
        active: themed.bigScreen && gameSlot.shown && (themed.pageModel?.viewing ?? false) && (themed.pageModel?.viewKind ?? 0) === 1
        sourceComponent: Rectangle {
            color: Kit.Tokens.voidFill
            Kit.NormalizedCanvas {
                id: viewerClipCanvas
                readonly property real boardUnit: viewerClipCanvas.designHeight / 1200
                Kit.VideoTile {
                    objectName: "themeViewerClip"
                    anchors.left: parent.left
                    anchors.right: parent.right
                    y: 34 * viewerClipCanvas.boardUnit
                    height: 990 * viewerClipCanvas.boardUnit
                    source: themed.pageModel.viewSource
                    still: themed.pageModel.hero
                    playing: true
                    muted: false
                    volume: themed.pageModel.clipVolume
                    fillMode: Image.PreserveAspectFit
                    delay: 1
                    fade: 0
                }
            }
        }
    }
    Slot {
        id: gameSlot
        objectName: "game." + themed.objectName
        role: Host.ThemeHost.Game
        host: host
        wanted: themed.pageModel !== null
        inputs: themed.inputs && !themed.cardOver && !(themed.pageModel?.asking ?? false)
        backdrop: (themed.pageModel?.asking ?? false) || (themed.cardOver && themed.cardUnder === Screens.Page)
        shown: themed.bigScreen && (themed.screens.shown === Screens.Page || (themed.cardOver && themed.cardUnder === Screens.Page)) && ((themed.pageModel?.themeDraws ?? true) || (themed.pageModel?.asking ?? false))
    }
    Binding {
        target: themed.pageModel
        property: "themeSections"
        value: themed.gameScreen?.pageSections ?? 0
        when: themed.pageModel !== null
    }
    Binding {
        target: themed.pageModel
        property: "themeSubpages"
        value: themed.gameScreen?.pageSubpages ?? 0
        when: themed.pageModel !== null
    }
    Slot {
        id: splashSlot
        objectName: "splash." + themed.objectName
        role: Host.ThemeHost.Splash
        host: host
        // A splash takes no keys: the window keeps its skip, and one placed in Home would take Home's focus as it goes.
        inputs: false
        // A splash that enters Home is drawn in the place Home names, between what Home draws under it and over it (1.10).
        parent: themed.leads && themed.homeScreen?.splashPlace ? themed.homeScreen.splashPlace : themed.splashLayer
        wanted: themed.bigScreen && themed.splashShown
        shown: themed.bigScreen && themed.splashShown
    }
    Slot {
        id: desktopLibrarySlot
        objectName: "desktopLibrary." + themed.objectName
        role: Host.ThemeHost.DesktopLibrary
        host: host
        wanted: !themed.bigScreen && themed.desktopLibraryWanted
        inputs: themed.inputs
        shown: !themed.bigScreen && themed.desktopView === 0 && !themed.desktopGameShown
    }
    Slot {
        id: desktopTableSlot
        objectName: "desktopTable." + themed.objectName
        role: Host.ThemeHost.DesktopTable
        host: host
        wanted: !themed.bigScreen && themed.desktopTableWanted
        inputs: themed.inputs
        shown: !themed.bigScreen && themed.desktopView === 1 && !themed.desktopGameShown
    }
    Slot {
        id: desktopPlayingSlot
        objectName: "desktopPlaying." + themed.objectName
        role: Host.ThemeHost.DesktopPlaying
        host: host
        wanted: !themed.bigScreen && themed.desktopPlayingWanted
        inputs: themed.inputs && themed.desktopPlayingInputs
        shown: !themed.bigScreen && themed.desktopGameShown
    }
    Slot {
        id: desktopSettingsSlot
        objectName: "desktopSettings." + themed.objectName
        role: Host.ThemeHost.DesktopSettings
        host: host
        wanted: !themed.bigScreen && themed.desktopSettingsWanted && themed.settingsModel !== null
        inputs: themed.inputs && !(themed.settingsModel?.listening ?? false) && !(themed.settingsModel?.typing ?? false) && !(themed.settingsModel?.bindingsShown ?? false) && !(themed.settingsModel?.shadersShown ?? false)
        shown: !themed.bigScreen && themed.desktopView === 2 && !themed.desktopGameShown && !(themed.settingsModel?.bindingsShown ?? false) && !(themed.settingsModel?.shadersShown ?? false)
    }
}
