pragma ComponentBehavior: Bound
import QtQuick
import QtMultimedia
import EmuSen.Kit as Kit

// Trusted host video preview stage for Home, feeding Library.previewFrame behind Home's backdrop.
Item {
    id: root
    property url source
    property bool muted: true
    readonly property bool software: GraphicsInfo.api === GraphicsInfo.Software
    readonly property bool showing: player.playbackState === MediaPlayer.PlayingState && (root.software ? frames.frames > 0 : player.position > 0)
    readonly property real position: player.position
    readonly property real duration: player.duration
    signal stageChanged(Item frame, bool showing, real position, real duration)
    onShowingChanged: root.stageChanged(root, root.showing, root.position, root.duration)
    onPositionChanged: root.stageChanged(root, root.showing, root.position, root.duration)
    onDurationChanged: root.stageChanged(root, root.showing, root.position, root.duration)
    onSourceChanged: {
        player.stop()
        frames.clear()
        root.stageChanged(root, false, 0, 0)
        if (root.source.toString().length > 0)
            startTimer.restart()
    }
    Component.onDestruction: root.stageChanged(null, false, 0, 0)
    VideoOutput {
        id: output
        anchors.fill: parent
        visible: !root.software
        fillMode: VideoOutput.PreserveAspectCrop
    }
    Kit.VideoFrames {
        id: frames
        objectName: "homeVideoFrames"
        anchors.fill: parent
        visible: root.software
    }
    MediaPlayer {
        id: player
        objectName: "homeVideoPlayer"
        loops: MediaPlayer.Infinite
        videoOutput: root.software ? frames.videoSink : output
        audioOutput: AudioOutput {
            id: sound
            muted: root.muted
            volume: 1
        }
    }
    Timer {
        id: startTimer
        interval: 350
        running: root.source.toString().length > 0
        onTriggered: {
            player.source = root.source
            player.play()
        }
    }
}
