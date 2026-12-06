pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Models
import EmuSen.Endymion
import EmuSen.App

// Desktop workspace models, telemetry/debug bridge, and DesktopShell loader.
Item {
    id: layer
    anchors.fill: parent

    required property var program
    required property Screens screens
    required property LibraryModel library
    required property SessionModel session
    required property SettingsModel settingsModel
    required property Clock clock
    required property Battery machineBattery
    required property PadReader pads
    required property Folders folders

    readonly property alias desktopModel: desktopModel
    readonly property alias desktopThemesModel: desktopThemesModel
    readonly property alias desktopToolsModel: desktopToolsModel
    readonly property alias desktopCollectionsModel: desktopCollectionsModel
    readonly property alias sysTelemetry: sysTelemetry
    readonly property alias debugWorkbench: debugWorkbench
    readonly property alias desktopShell: desktopShell

    DesktopModel {
        id: desktopModel
        objectName: "desktopModel"
        library: layer.library
        session: layer.session
        settings: layer.settingsModel
        themeName: layer.program.themeHost ? layer.program.themeHost.host.name : ""
        hasGame: layer.session.running
        gamePaused: layer.session.paused
        gameShown: layer.program.gameShown || layer.program.pauseShown
        fullScreen: layer.program.fullScreenAsked
        controllers: layer.pads.connected
        clockText: layer.clock.shortTime
        battery: layer.machineBattery.level
        onLaunchRequested: (path) => layer.program.play(path)
        onLaunchFromRequested: (path, state) => layer.program.playFrom(path, state)
        onResumeRequested: layer.screens.resume()
        onOpenFolderRequested: (path) => layer.folders.open(path)
        onPageRequested: (path) => {
            layer.program.inHand = path
            layer.screens.openGame(path)
        }
        onDoorRequested: (name) => layer.screens.openDesktopDoor(name)
        onToggleFullScreenRequested: layer.program.applyFullScreenToggle()
    }
    Connections {
        target: desktopModel
        function onDrawerOpenChanged() { layer.program.settleFocus() }
    }
    ThemesModel {
        id: desktopThemesModel
        objectName: "desktopFeedThemesModel"
        platformLibrary: layer.program.platformLibrary
        builtIns: BuiltInThemes.manifests
        open: !layer.program.bigScreen && (layer.program.themeHost?.hasDesktopFace ?? false)
        onUsed: (folder) => layer.program.theme = folder
        onRestyled: (esde) => {
            layer.program.esdeChosen = layer.program.esdeChosen && esde
            layer.library.restyle()
        }
    }
    ToolsHubModel {
        id: desktopToolsModel
        objectName: "desktopFeedToolsModel"
        library: layer.library
        settings: layer.settingsModel
        screens: layer.screens
    }
    CollectionsEclipseModel {
        id: desktopCollectionsModel
        objectName: "desktopFeedCollectionsModel"
        library: layer.library
        screens: layer.screens
    }
    Connections {
        target: layer.library
        enabled: !layer.program.bigScreen && (layer.program.themeHost?.hasDesktopFace ?? false)
        function onLoadingChanged() { desktopToolsModel.refresh() }
        function onToolSummariesChanged() { desktopToolsModel.refresh() }
        function onMetadataChanged() { desktopToolsModel.refresh() }
    }
    Connections {
        target: layer.library
        enabled: !layer.program.bigScreen && (layer.program.themeHost?.hasDesktopFace ?? false)
        function onLoadingChanged() { desktopCollectionsModel.refresh() }
        function onCollectionsChanged() { desktopCollectionsModel.refresh() }
    }
    Connections {
        target: layer.settingsModel
        enabled: !layer.program.bigScreen && (layer.program.themeHost?.hasDesktopFace ?? false)
        function onReadyChanged() { desktopToolsModel.refresh() }
        function onSaved() { desktopToolsModel.refresh() }
    }
    Connections {
        target: layer.program
        enabled: !layer.program.bigScreen
        function onBigScreenChanged() { desktopModel.refresh() }
    }
    Connections {
        target: layer.library
        enabled: !layer.program.bigScreen
        function onLoadingChanged() { desktopModel.refresh() }
        function onHomeLinesChanged() { desktopModel.refresh() }
        function onMetadataChanged() { desktopModel.refresh() }
    }
    Connections {
        target: layer.settingsModel
        enabled: !layer.program.bigScreen
        function onReadyChanged() { desktopModel.refresh() }
        function onSectionChanged() { desktopModel.refresh() }
        function onTrailChanged() { desktopModel.refresh() }
        function onDataChanged() { desktopModel.refresh() }
        function onModelReset() { desktopModel.refresh() }
        function onFocusedChanged() { desktopModel.refresh() }
    }
    Connections {
        target: layer.session
        enabled: !layer.program.bigScreen
        function onCardFactsChanged() { desktopModel.refresh() }
        function onFpsWordsChanged() { desktopModel.refresh() }
        function onSlotChanged() { desktopModel.refresh() }
        function onSpeedChanged() { desktopModel.refresh() }
        function onMasterCheatsChanged() { desktopModel.refresh() }
    }
    SysTelemetryModel {
        id: sysTelemetry
        objectName: "sysTelemetry"
        platformLibrary: layer.program.platformLibrary
        active: !layer.program.splashShown && (layer.program.bigDebugShown || (!layer.program.bigScreen && (desktopModel.view === 3 || desktopModel.debugDocked || layer.screens.shown === Screens.Debug)))
    }
    DebugWorkbenchModel {
        id: debugWorkbench
        objectName: "debugWorkbench"
        platformLibrary: layer.program.platformLibrary
        session: layer.session
        telemetry: sysTelemetry
        open: layer.program.bigDebugShown || (!layer.program.bigScreen && (desktopModel.view === 3 || desktopModel.debugDocked || layer.screens.shown === Screens.Debug))
    }
    Timer {
        interval: 200
        repeat: true
        running: debugWorkbench.open && debugWorkbench.autoRefresh
        onTriggered: debugWorkbench.refresh()
    }
    Connections {
        target: layer.screens
        enabled: !layer.program.bigScreen
        function onShownChanged() { desktopModel.syncDebugScreen(layer.screens.shown === Screens.Debug) }
    }
    Connections {
        target: desktopModel
        enabled: !layer.program.bigScreen && (desktopModel.view === 3 || desktopModel.debugDocked || layer.screens.shown === Screens.Debug)
        function onViewChanged() { layer.screens.exitDebugIf(desktopModel.view === 3) }
        function onDebugDockedChanged() { debugWorkbench.refresh() }
    }
    Connections {
        target: desktopModel
        enabled: !layer.program.bigScreen && (desktopModel.view === 3 || desktopModel.debugDocked)
        function onViewChanged() { debugWorkbench.refresh() }
    }
    Loader {
        id: desktopShell
        objectName: "desktopShellLoader"
        anchors.fill: parent
        active: !layer.program.bigScreen && !layer.program.splashShown
        visible: active
        focus: active && !(layer.program.themeHost?.takesFocus ?? false) && !(desktopModel.gameShown && !desktopModel.drawerOpen && !desktopModel.debugDocked) && !layer.settingsModel.bindingsShown && !layer.settingsModel.shadersShown && !layer.settingsModel.typing && !layer.settingsModel.listening && !layer.program.desktopOverlayShown
        onFocusChanged: layer.program.settleFocus()
        onLoaded: {
            desktopModel.refresh()
            layer.program.settleFocus()
        }
        onActiveChanged: if (!active) layer.program.settleFocus()
        sourceComponent: DesktopShell {
            model: desktopModel
            session: layer.session
            settings: layer.settingsModel
            library: layer.library
            debugModel: debugWorkbench
            telemetry: sysTelemetry
            platformLibrary: layer.program.platformLibrary
            builtInManifests: BuiltInThemes.manifests
            themedViewActive: !layer.program.bigScreen && (desktopModel.gameShown ? (layer.program.themeHost?.desktopPlaying ?? false) : desktopModel.view === 0 ? (layer.program.themeHost?.desktopLibrary ?? false) : desktopModel.view === 1 ? (layer.program.themeHost?.desktopTable ?? false) : desktopModel.view === 2 ? (layer.program.themeHost?.desktopSettings ?? false) : false)
            onBigPictureRequested: layer.program.bigScreen = true
            onFullScreenRequested: layer.program.applyFullScreenToggle()
            onLibraryRequested: {
                layer.session.pause()
                layer.screens.library()
            }
            onDisplaySettingsRequested: {
                layer.session.pause()
                layer.screens.library()
            }
            onFullDebugRequested: {
                layer.session.pause()
                layer.screens.library()
            }
            onThemeUsed: (folder) => layer.program.theme = folder
            onThemeRestyled: (esde) => layer.program.esdeChosen = layer.program.esdeChosen && esde
        }
    }
}
