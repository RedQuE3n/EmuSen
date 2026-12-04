pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.Models

// The Pause Card, opened by the chord over the game; the game resumes once the card has slid away (EmuSen_Interface.md §20.6).
Kit.NormalizedCanvas {
    id: cardCanvas
    objectName: "cardCanvas"
    required property Screens screens
    required property LibraryModel library
    required property SessionModel session
    required property SettingsModel settings
    required property int padFamily
    required property bool pauseShown
    required property bool gameShown
    property bool bigScreen: true
    property Clock clock: null
    property int battery: -1
    property bool overlayHidden: false
    property bool instantClose: false
    property int cheatSearchHits: 0
    property int cheatSearchFrozen: 0
    property bool cheatSearchActive: false
    readonly property alias pauseModel: card.model
    readonly property alias slide: card.slide
    visible: cardCanvas.bigScreen && !cardCanvas.overlayHidden && (card.open || card.leaving)
    signal focusActive()
    signal rewindWindowAsked()
    signal cheatSearchAsked()
    signal systemDebugAsked()
    signal coreOptionsAsked()
    signal openRewindFromPlay()
    signal openPickSlot()
    onFocusActive: if (card.open && !cardCanvas.overlayHidden) card.forceActiveFocus()
    onOpenRewindFromPlay: {
        if (!cardCanvas.bigScreen || !cardCanvas.gameShown) return
        cardCanvas.session.pause()
        cardCanvas.screens.menu()
        card.model.openRewindWindow()
        if (card.model.rewindWindowOpen)
            cardCanvas.rewindWindowAsked()
    }
    onOpenPickSlot: {
        if (!cardCanvas.bigScreen) return
        cardCanvas.session.pause()
        cardCanvas.screens.menu()
        card.model.openLoadSlots()
    }
    Connections {
        target: cardCanvas.session
        function onRewindWindowAsked() { cardCanvas.openRewindFromPlay() }
        function onPickSlotAsked() { cardCanvas.openPickSlot() }
    }
    PauseCard {
        id: card
        anchors.fill: parent
        library: cardCanvas.library
        session: cardCanvas.session
        settings: cardCanvas.settings
        padFamily: cardCanvas.padFamily
        pixelScale: cardCanvas.unit
        battery: cardCanvas.battery
        clockText: cardCanvas.clock ? cardCanvas.clock.shortTime : ""
        cheatSearchHits: cardCanvas.cheatSearchHits
        cheatSearchFrozen: cardCanvas.cheatSearchFrozen
        cheatSearchActive: cardCanvas.cheatSearchActive
        instantClose: cardCanvas.instantClose
        open: cardCanvas.bigScreen && cardCanvas.pauseShown
        focus: cardCanvas.bigScreen && !cardCanvas.overlayHidden && cardCanvas.pauseShown
        onResumed: cardCanvas.screens.play()
        onBackToLibrary: cardCanvas.screens.library()
        onCheatsToolAsked: cardCanvas.screens.openCheats()
        onRewindWindowAsked: cardCanvas.rewindWindowAsked()
        onCheatSearchAsked: cardCanvas.cheatSearchAsked()
        onSystemDebugAsked: cardCanvas.systemDebugAsked()
        onCoreOptionsAsked: cardCanvas.coreOptionsAsked()
        onShadersAsked: cardCanvas.screens.openTool(card.model.shadersToolKey)
        onQuitGame: {
            cardCanvas.session.close()
            cardCanvas.screens.closed()
        }
        onQuitAll: cardCanvas.screens.quit()
        onGone: if (cardCanvas.gameShown) cardCanvas.session.resume()
    }
}
