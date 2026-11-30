pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.App

// A theme's splash that enters Home (EmuSen_Qt.md §3.5.3): the window's clock for it, held at its first frame until the start has read what Home shows and the sound is ready, the skip, and the sound.
Item {
    id: lead
    // The chosen theme's host, whose splash leads the start.
    property ThemeHost host: null
    // The window shows a splash (AppSettings.StartupSplash) and this one leads it.
    property bool shown: false
    // A read the start makes is still out: the library's, the look's, the settings'.
    property bool reading: true
    property string platformLibrary
    // AppSettings.NavigationSounds, and the Sound volume once the settings are read.
    property bool sounds: true
    property real volume: 1
    readonly property var screen: lead.host?.splashScreen ?? null
    // The screen's length, whether it is drawn still, and its sound, kept once read: the screen goes with the splash.
    property real length: 0
    property bool still: false
    property url source
    // Everything the splash waits for is in, as it stands now.
    readonly property bool ready: lead.shown && lead.length > 0 && !lead.reading && (sound.settled || lead.source.toString() === "")
    // Ready once and kept, so a later read (a library refresh) neither runs the clock again from 0 nor plays the sound again.
    property bool started: false
    // The clock runs from here, and the sound with it.
    readonly property bool set: lead.started
    property real clock: 0
    property bool skipped: false
    readonly property bool ended: lead.length > 0 && lead.clock >= lead.length
    // The hand-over after the splash, from Home whole to the sound's last sample, in ms; 0 without a sound or once given up (R-20261123-24).
    readonly property real ease: lead.length > 0 && sound.rate > 0 ? Math.max(0, sound.frames * 1000 / sound.rate - lead.length) : 0
    // The moment drawn: the clock's, under reduced motion (the screen's `still`) the last frame, then Home whole at once.
    readonly property real time: lead.still ? (lead.done ? lead.length + lead.ease : lead.length) : lead.clock
    // Ended, and the press that skipped it let go, so it is no press of Home's; once so, it stays so.
    readonly property bool finished: lead.ended && lead.set && !Kit.PadRouter.pending
    property bool done: false
    readonly property alias sound: sound
    focus: lead.shown && !lead.done
    visible: lead.shown && !lead.done
    // A press or a tap: to the last frame, the sound let go softly; one before the clock runs is kept for when it does.
    signal skipAsked()
    onSkipAsked: {
        lead.skipped = true
        if (lead.set && !lead.ended) {
            lead.clock = lead.length + lead.ease
            sound.end(Kit.Tokens.fade)
        }
    }
    onReadyChanged: if (lead.ready) lead.started = true
    onSetChanged: {
        if (!lead.set)
            return
        if (lead.skipped)
            lead.clock = lead.length + lead.ease
        else if (!lead.done)
            sound.start()
    }
    onFinishedChanged: if (lead.finished) lead.done = true
    // Read from the screen while it is placed, and kept after.
    Binding {
        target: lead
        property: "length"
        value: lead.screen?.length ?? 0
        when: lead.screen !== null
        restoreMode: Binding.RestoreNone
    }
    Binding {
        target: lead
        property: "still"
        value: lead.screen?.still ?? false
        when: lead.screen !== null
        restoreMode: Binding.RestoreNone
    }
    Binding {
        target: lead
        property: "source"
        // As the theme writes it, from its screen's own file (Qt 6, "Qt.resolvedUrl(url, context)").
        value: lead.screen ? Qt.resolvedUrl(lead.screen.sound.source, lead.screen) : ""
        when: lead.screen !== null
        restoreMode: Binding.RestoreNone
    }
    // The clock on Qt's animation clock, which a test's harness holds and steps (EmuSen_Kit.md §7.36), through the hand-over.
    NumberAnimation {
        target: lead
        property: "clock"
        from: 0
        to: lead.length + lead.ease
        duration: lead.length + lead.ease
        running: lead.set && !lead.skipped
    }
    // The sound waited for from the first frame for the splash's own length at most, then given up: the splash plays silent (EmuSen_Qt.md §3.5.3).
    PauseAnimation {
        duration: lead.length
        running: !lead.started && !lead.done && lead.shown && lead.length > 0 && lead.source.toString() !== "" && !sound.settled
        onFinished: sound.giveUp()
    }
    SoundFile {
        id: file
        objectName: "splashSoundFile"
        source: lead.source
        rate: sound.rate
        channels: sound.channels
        onReadChanged: if (file.read) sound.keep()
    }
    SplashSound {
        id: sound
        objectName: "splashSound"
        platformLibrary: lead.platformLibrary
        folder: lead.host?.folder ?? ""
        source: file.source
        file: file
        on: lead.sounds
        volume: lead.volume
    }
    // Every key is kept from the screens behind; one the kit's map makes a press skips, through the router as the pad's do.
    Keys.onPressed: (event) => {
        event.accepted = true
        if (Kit.PadRouter.pushKey(event.key, event.modifiers))
            lead.skipAsked()
    }
    TapHandler {
        acceptedButtons: Qt.AllButtons
        onTapped: lead.skipAsked()
    }
    Connections {
        target: Kit.PadRouter
        enabled: lead.activeFocus
        function onPressed(button) { lead.skipAsked() }
    }
    Timer {
        interval: 8
        repeat: true
        running: lead.activeFocus && Kit.PadRouter.clockRunning && Kit.PadRouter.pending
        onTriggered: Kit.PadRouter.pump()
    }
}
