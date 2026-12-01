pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Pre-launch prompts (core approval, firmware) and the 3-second skippable Eclipse 2.0 Launch Marquee.
Kit.NormalizedCanvas {
    id: launchCanvas
    objectName: "launchCanvas"
    required property LaunchModel launch
    required property int padFamily
    readonly property real boardHeight: 1200
    readonly property real px: launchCanvas.designHeight / launchCanvas.boardHeight
    visible: launchCanvas.launch.asking || launchCanvas.launch.marqueeShown

    Kit.Frame {
        id: launchFrame
        anchors.fill: parent
        form: Kit.Forms.BigScreen
        surfaceDrawn: false
        helpShown: false
        focus: launchCanvas.launch.asking
        visible: launchCanvas.launch.asking
        controller.navigationShown: false
        QuestionHost {
            id: launchQuestion
            objectName: "launchQuestion"
            controller: launchFrame.controller
            title: launchCanvas.launch.title
            sentences: launchCanvas.launch.sentences
            caption: launchCanvas.launch.caption
            choices: launchCanvas.launch.choices
            backIndex: launchCanvas.launch.backIndex
            padFamily: launchCanvas.padFamily
            titleFont: Qt.font({ family: Kit.Tokens.faceLabel, pixelSize: Kit.Tokens.fontTitle, weight: Kit.Tokens.weightTitle })
            bodyFont: Qt.font({ family: Kit.Tokens.faceText, pixelSize: Kit.Tokens.fontBody })
            captionFont: Qt.font({ family: Kit.Tokens.faceText, pixelSize: Kit.Tokens.fontCaption })
            rowFont: Qt.font({ family: Kit.Tokens.faceText, pixelSize: Kit.Tokens.fontRow })
            helpFont: Qt.font({ family: Kit.Tokens.faceText, pixelSize: 20 })
            help: HelpModel {
                screen: launchCanvas.launch.help
            }
            showing: launchCanvas.launch.asking
            onChosen: (index) => launchCanvas.launch.answer(index)
        }
    }

    // 3-second skippable Eclipse 2.0 Launch Marquee card before session handoff.
    FocusScope {
        id: marqueeRoot
        objectName: "launchMarquee"
        anchors.fill: parent
        visible: launchCanvas.launch.marqueeShown && !launchCanvas.launch.asking
        focus: marqueeRoot.visible

        Timer {
            id: marqueeTick
            interval: 50
            repeat: true
            running: marqueeRoot.visible
            onTriggered: launchCanvas.launch.tickMarquee(50)
        }

        Keys.onReturnPressed: (event) => {
            launchCanvas.launch.skipMarquee()
            event.accepted = true
        }
        Keys.onEnterPressed: (event) => {
            launchCanvas.launch.skipMarquee()
            event.accepted = true
        }
        Keys.onSpacePressed: (event) => {
            launchCanvas.launch.skipMarquee()
            event.accepted = true
        }
        Keys.onEscapePressed: (event) => {
            launchCanvas.launch.cancelMarquee()
            event.accepted = true
        }
        Connections {
            target: Kit.PadRouter
            enabled: marqueeRoot.visible
            function onPressed(button, repeat, jump) { launchCanvas.launch.handleMarqueePad(button, repeat) }
        }

        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                GradientStop { position: 0.0; color: ThemeInk.voidFill }
                GradientStop { position: 1.0; color: ThemeInk.surface }
            }
        }

        EclipseLimbBackdrop {
            anchors.fill: parent
            unit: launchCanvas.px
            pixelScale: launchCanvas.unit
            accentOverride: ThemeInk.corona
        }

        Column {
            anchors.centerIn: parent
            spacing: 28 * launchCanvas.px

            // Centered 320px glowing circular stage with game cover or console planet.
            Rectangle {
                id: stageRing
                objectName: "launchMarqueeStage"
                anchors.horizontalCenter: parent.horizontalCenter
                width: 320 * launchCanvas.px
                height: 320 * launchCanvas.px
                radius: 160 * launchCanvas.px
                color: Qt.rgba(246 / 255, 231 / 255, 216 / 255, 0.08)
                border.width: 2 * launchCanvas.px
                border.color: Qt.rgba(246 / 255, 231 / 255, 216 / 255, 0.42)

                CardPlanet {
                    objectName: "launchMarqueePlanet"
                    anchors.centerIn: parent
                    visible: launchCanvas.launch.marqueeEmptyBios || coverImg.status !== Image.Ready
                    unit: launchCanvas.px
                    planet: launchCanvas.launch.marqueePlanet
                    side: 140
                }

                Image {
                    id: coverImg
                    objectName: "launchMarqueeCover"
                    anchors.centerIn: parent
                    visible: !launchCanvas.launch.marqueeEmptyBios && status === Image.Ready
                    width: 186 * launchCanvas.px
                    height: 238 * launchCanvas.px
                    source: launchCanvas.launch.marqueeCover
                    fillMode: Image.PreserveAspectFit
                    asynchronous: true
                }
            }

            // Title / Clear Logo marquee + metadata summary line.
            Column {
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 12 * launchCanvas.px

                Image {
                    id: logoImg
                    objectName: "launchMarqueeLogo"
                    anchors.horizontalCenter: parent.horizontalCenter
                    visible: !launchCanvas.launch.marqueeEmptyBios && status === Image.Ready
                    height: 54 * launchCanvas.px
                    width: 420 * launchCanvas.px
                    source: launchCanvas.launch.marqueeLogo
                    fillMode: Image.PreserveAspectFit
                    asynchronous: true
                }

                CardLine {
                    objectName: "launchMarqueeTitle"
                    anchors.horizontalCenter: parent.horizontalCenter
                    visible: launchCanvas.launch.marqueeEmptyBios || logoImg.status !== Image.Ready
                    unit: launchCanvas.px
                    boardLine: true
                    size: 42
                    weight: Font.Bold
                    color: ThemeInk.overArt
                    text: launchCanvas.launch.marqueeTitle
                }

                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    spacing: 10 * launchCanvas.px

                    CardPlanet {
                        anchors.verticalCenter: parent.verticalCenter
                        unit: launchCanvas.px
                        planet: launchCanvas.launch.marqueePlanet
                        side: 20
                    }

                    CardLine {
                        objectName: "launchMarqueeSummary"
                        anchors.verticalCenter: parent.verticalCenter
                        unit: launchCanvas.px
                        boardLine: true
                        size: 18
                        color: ThemeInk.muted
                        text: launchCanvas.launch.marqueeSummary
                    }

                    CoreSymbol {
                        objectName: "launchMarqueeCoreSymbol"
                        anchors.verticalCenter: parent.verticalCenter
                        name: launchCanvas.launch.marqueeCore
                        libretro: launchCanvas.launch.marqueePlanet === -1
                        unit: launchCanvas.px
                        side: 16
                        fallbackInk: ThemeInk.muted
                        cut: ThemeInk.voidFill
                    }
                }
            }

            // Animated progress bar + Skip (Accept) & Cancel (Back) actions.
            Row {
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 14 * launchCanvas.px

                Rectangle {
                    id: track
                    objectName: "launchMarqueeProgressTrack"
                    anchors.verticalCenter: parent.verticalCenter
                    width: 380 * launchCanvas.px
                    height: 8 * launchCanvas.px
                    radius: 4 * launchCanvas.px
                    color: Qt.rgba(1, 1, 1, 0.16)

                    Rectangle {
                        objectName: "launchMarqueeProgressFill"
                        width: track.width * Math.max(0, Math.min(1, launchCanvas.launch.marqueeProgress))
                        height: track.height
                        radius: track.radius
                        color: ThemeInk.corona
                    }
                }

                Rectangle {
                    objectName: "launchMarqueeSkipBtn"
                    width: skipWords.implicitWidth + 28 * launchCanvas.px
                    height: 38 * launchCanvas.px
                    radius: 19 * launchCanvas.px
                    color: Kit.Tokens.accent
                    CardLine {
                        id: skipWords
                        anchors.centerIn: parent
                        unit: launchCanvas.px
                        boardLine: true
                        size: 15
                        weight: Font.Bold
                        color: Kit.Tokens.overAccent
                        text: launchCanvas.launch.marqueeSkipLabel
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: launchCanvas.launch.skipMarquee()
                    }
                }

                Rectangle {
                    objectName: "launchMarqueeCancelBtn"
                    width: cancelWords.implicitWidth + 28 * launchCanvas.px
                    height: 38 * launchCanvas.px
                    radius: 19 * launchCanvas.px
                    color: ThemeInk.rowSurface
                    border.width: 1 * launchCanvas.px
                    border.color: ThemeInk.hairline
                    CardLine {
                        id: cancelWords
                        anchors.centerIn: parent
                        unit: launchCanvas.px
                        boardLine: true
                        size: 15
                        weight: Font.DemiBold
                        color: Kit.Tokens.text
                        text: launchCanvas.launch.marqueeCancelLabel
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: launchCanvas.launch.cancelMarquee()
                    }
                }
            }
        }
    }
}
