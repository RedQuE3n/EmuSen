pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Dialogs
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.Endymion
import EmuSen.App

// Settings model, folder dialogs, Eclipse settings workbenches, and keyboard/key-listener overlays.
Item {
    id: layer
    anchors.fill: parent

    required property var program
    required property Screens screens
    required property LibraryModel library
    required property SessionModel session
    required property PadReader pads
    required property Clock clock
    required property Battery machineBattery
    required property DesktopModel desktopModel
    required property CoreSettingsModel coreSettingsModel

    readonly property alias settingsModel: settingsModel
    readonly property alias folders: folders
    readonly property alias settingsSlot: settingsSlot
    readonly property alias settingsEclipseBindings: settingsEclipseBindings
    readonly property alias settingsEclipseShaders: settingsEclipseShaders
    readonly property alias settingsEclipseSaves: settingsEclipseSaves
    readonly property alias settingsThemeTypingScope: settingsThemeTypingScope
    readonly property alias settingsThemeListener: settingsThemeListener

    // Settings from Home's Settings place and the Home card's Settings row.
    SettingsModel {
        id: settingsModel
        objectName: "settingsModel"
        platformLibrary: layer.program.platformLibrary
        cores: layer.library.cores
        builtIns: BuiltInThemes.manifests
        themedSettings: layer.program.bigScreen ? (layer.program.themeHost?.settings ?? false) : (layer.program.themeHost?.desktopSettings ?? false)
        eclipseShaders: layer.screens.eclipse
        open: (layer.program.bigScreen && (layer.screens.shown === Screens.Settings || (layer.screens.shown === Screens.HomeCard && layer.screens.homeCardOrigin === Screens.Settings) || (layer.program.pauseShown && !settingsModel.ready))) || (!layer.program.bigScreen && (layer.desktopModel.view === 2 || layer.program.gameShown || (layer.program.pauseShown && !settingsModel.ready)))
        facts: layer.library.loading ? "" : layer.library.settingsFacts(layer.session.running ? layer.session.game : "")
        gamePads: layer.pads.gamePads
        gameMode: layer.program.gameMode
        onDoor: (name) => layer.program.bigScreen ? layer.screens.act(name) : layer.desktopModel.handleSettingsDoor(name)
        onLever: (system, id, value) => layer.session.setLever(system, id, value)
        onOpenFolder: (path) => folders.open(path)
        onChooseFolder: (key, start) => folders.choose(key, start)
        onThemeUsed: (folder) => layer.program.theme = folder
        onCoreOptionsAsked: (system, coreName) => layer.coreSettingsModel.openForConsole(system)
        onThemeRestyled: (esde) => {
            layer.program.esdeChosen = layer.program.esdeChosen && esde
            layer.library.restyle()
        }
        onSaved: {
            layer.library.refresh()
            layer.session.readPicture()
            if (layer.program.platformLibrary.length > 0)
                layer.program.coverStores = BuiltInThemes.refreshCoverStores(layer.program.platformLibrary, layer.program.coverStores)
        }
    }
    // Program folder actions for opening the file manager and selecting directories via portal dialog.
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
    // Instantiated only while shown so settings changes cost no frames behind other screens.
    Loader {
        id: settingsSlot
        objectName: "settingsSlot"
        anchors.fill: parent
        active: layer.program.bigScreen && layer.screens.shown === Screens.Settings && !(layer.program.themeHost?.settings ?? false) && !(layer.screens.eclipse && layer.screens.settingsShadersTool)
        focus: active && !layer.coreSettingsModel.open
        onActiveChanged: if (!active) layer.program.settleFocus()
        onLoaded: {
            const shown = settingsSlot.item as SettingsScreen
            shown.layout.focusRow(settingsModel.focused)
            shown.placed = true
            layer.program.settleFocus()
        }
        sourceComponent: SettingsScreen {
            settings: settingsModel
            padFamily: layer.program.padFamily
            inputs: !layer.program.splashShown
            onBacked: layer.screens.back()
            onActed: (key) => layer.screens.act(key)
        }
    }
    // Settings.qml answers to the model while the chosen theme draws Settings.
    Connections {
        target: settingsModel
        enabled: layer.program.bigScreen ? (((layer.program.themeHost?.settings ?? false) || (layer.screens.eclipse && layer.screens.settingsShadersTool)) && layer.screens.shown === Screens.Settings) : ((layer.program.themeHost?.desktopSettings ?? false) && layer.desktopModel.view === 2 && !layer.desktopModel.gameShown)
        function onLeft() { layer.screens.back() }
        function onPassed(key) { layer.screens.act(key) }
        function onRefocus(row) { settingsModel.setFocused(row) }
    }
    Connections {
        target: settingsModel
        enabled: layer.program.bigScreen ? (layer.screens.shown === Screens.Pause || (((layer.program.themeHost?.settings ?? false) || (layer.screens.eclipse && layer.screens.settingsShadersTool)) && layer.screens.shown === Screens.Settings)) : ((layer.program.themeHost?.desktopSettings ?? false) && layer.desktopModel.view === 2 && !layer.desktopModel.gameShown)
        function onTypeWords(start) { settingsThemeTypist.setText(start, start.length) }
    }
    // Eclipse Controller Bindings (#12) and Keyboard Keys (#75), program-drawn over themed Settings.
    Loader {
        id: settingsEclipseBindings
        objectName: "settingsEclipseBindings"
        anchors.fill: parent
        active: !layer.program.splashShown && settingsModel.bindingsShown && (layer.program.bigScreen ? ((layer.program.themeHost?.settings ?? false) && layer.screens.shown === Screens.Settings) : (layer.desktopModel.view === 2 && !layer.desktopModel.gameShown))
        focus: active && !layer.session.resumeAsked
        onActiveChanged: if (!active) layer.program.settleFocus()
        sourceComponent: ControllersEclipse {
            settings: settingsModel
            padFamily: layer.program.padFamily
            battery: layer.machineBattery.level
            clockText: layer.clock.shortTime
            inputs: !layer.program.splashShown && !layer.session.resumeAsked
        }
    }
    // Eclipse Shaders (#20), program-drawn over themed Settings or from Tools -> Shaders.
    Loader {
        id: settingsEclipseShaders
        objectName: "settingsEclipseShaders"
        anchors.fill: parent
        active: !layer.program.splashShown && settingsModel.shadersShown && layer.screens.eclipse && (layer.program.bigScreen ? (((layer.program.themeHost?.settings ?? false) || layer.screens.settingsShadersTool) && layer.screens.shown === Screens.Settings) : (layer.desktopModel.view === 2 && !layer.desktopModel.gameShown))
        focus: active && !settingsModel.typing && !layer.session.resumeAsked
        onFocusChanged: if (settingsEclipseShaders.focus) settingsEclipseShaders.forceActiveFocus()
        onLoaded: if (settingsEclipseShaders.focus) settingsEclipseShaders.forceActiveFocus()
        onActiveChanged: if (!active) layer.program.settleFocus()
        sourceComponent: ShadersEclipse {
            settings: settingsModel
            session: layer.session
            hostFeed: layer.program.feed
            padFamily: layer.program.padFamily
            battery: layer.machineBattery.level
            clockText: layer.clock.shortTime
            inputs: !layer.program.splashShown && !layer.session.resumeAsked
            rightStickX: layer.pads.rightStickX
        }
    }
    // Tool 7: Eclipse 2.0 3-column Memory Cards & Saves workbench.
    Loader {
        id: settingsEclipseSaves
        objectName: "settingsEclipseSaves"
        anchors.fill: parent
        active: !layer.program.splashShown && settingsModel.savesShown && layer.screens.eclipse && (layer.program.bigScreen ? (((layer.program.themeHost?.settings ?? false) || layer.screens.shown === Screens.Settings) && layer.screens.shown === Screens.Settings) : (layer.desktopModel.view === 2 && !layer.desktopModel.gameShown))
        focus: active && !settingsModel.typing && !layer.session.resumeAsked
        onFocusChanged: if (settingsEclipseSaves.focus) settingsEclipseSaves.forceActiveFocus()
        onLoaded: if (settingsEclipseSaves.focus) settingsEclipseSaves.forceActiveFocus()
        onActiveChanged: if (!active) layer.program.settleFocus()
        sourceComponent: MemoryCardsEclipse {
            settings: settingsModel
            padFamily: layer.program.padFamily
            battery: layer.machineBattery.level
            clockText: layer.clock.shortTime
            inputs: !layer.program.splashShown && !layer.session.resumeAsked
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
        active: !layer.program.splashShown && settingsModel.typing && (layer.program.bigScreen ? (layer.screens.shown === Screens.Pause || (((layer.program.themeHost?.settings ?? false) || (layer.screens.eclipse && layer.screens.settingsShadersTool)) && layer.screens.shown === Screens.Settings)) : (layer.desktopModel.view === 2 && !layer.desktopModel.gameShown))
        focus: active
        onFocusChanged: if (focus) layer.program.settleFocus()
        onLoaded: if (focus) settingsThemeTypingScope.forceActiveFocus()
        onActiveChanged: if (!active) layer.program.settleFocus()
        sourceComponent: Kit.NormalizedCanvas {
            id: settingsThemeTypingCanvas
            Kit.Frame {
                id: settingsThemeTyping
                objectName: "settingsTyping"
                anchors.fill: parent
                focus: true
                padFamily: layer.program.padFamily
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
    // Key listener for Hotkeys rebinding while the chosen theme draws Settings.
    FocusScope {
        id: settingsThemeListener
        objectName: "settingsThemeListener"
        focus: !layer.program.splashShown && !settingsModel.bindingsShown && settingsModel.listening && !settingsModel.listeningPad && (layer.program.bigScreen ? ((layer.program.themeHost?.settings ?? false) && layer.screens.shown === Screens.Settings) : (layer.desktopModel.view === 2 && !layer.desktopModel.gameShown))
        onFocusChanged: if (focus) layer.program.settleFocus()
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
    // Console options asked on Choose a console open Settings at that console's page.
    Connections {
        target: layer.screens
        function onSettingsAtChanged() { settingsModel.openConsole(layer.screens.settingsAt) }
    }
    Connections {
        target: layer.screens
        enabled: layer.screens.settingsTool.length > 0
        function onSettingsToolChanged() { layer.screens.applySettingsTool() }
    }
    Connections {
        target: settingsModel
        enabled: layer.screens.shown === Screens.Settings && layer.screens.settingsTool.length > 0
        function onReadyChanged() { layer.screens.applySettingsTool() }
    }
    Connections {
        target: settingsModel
        enabled: layer.screens.shown === Screens.Settings && layer.screens.settingsTool.length > 0 && settingsModel.ready
        function onTrailChanged() { layer.screens.checkToolsSettingsTrail() }
        function onShadersChanged() { layer.screens.checkToolsSettingsTrail() }
    }
}
