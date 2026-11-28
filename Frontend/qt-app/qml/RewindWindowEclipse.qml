pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Dedicated centered Rewind Preview Window over paused gameplay (Eclipse 2.0).
FocusScope {
    id: root
    objectName: "rewindWindowCanvas"
    required property PauseModel pauseModel
    property int padFamily: Kit.Families.Xbox
    readonly property real boardHeight: 1200
    readonly property real boardUnit: Kit.CanvasUnits.designHeight / root.boardHeight
    readonly property var win: root.pauseModel.rewindWindow
    readonly property int frameCount: root.win?.count ?? 0
    readonly property int frameAt: root.win?.at ?? 0
    signal closed()

    Kit.NormalizedCanvas {
        id: canvas

        Kit.Frame {
            id: frame
            objectName: "rewindFrame"
            anchors.fill: parent
            focus: true
            form: Kit.Forms.BigScreen
            surfaceDrawn: false
            helpShown: false
            padFamily: root.padFamily
            controller.navigationShown: false
            Connections {
                target: frame.controller
                function onBackDeclined() { root.closed() }
            }
            Kit.Walkable {
                id: keyScope
                objectName: "rewindWindowFocus"
                anchors.fill: parent
                controller: frame.controller
                focus: true
                Component.onCompleted: forceActiveFocus()
                onActivated: root.pauseModel.commitRewindWindow()
                onActiveFocusChanged: if (!activeFocus) root.pauseModel.setRewindHolding(false)
                Keys.onLeftPressed: (event) => {
                    event.accepted = true
                    root.pauseModel.stepRewindWindow(-1, event.isAutoRepeat)
                }
                Keys.onRightPressed: (event) => {
                    event.accepted = true
                    root.pauseModel.stepRewindWindow(1, event.isAutoRepeat)
                }
                Keys.onReleased: (event) => {
                    if ((event.key === Qt.Key_Left || event.key === Qt.Key_Right) && !event.isAutoRepeat)
                        root.pauseModel.setRewindHolding(false)
                }
                Keys.onPressed: (event) => {
                    if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) {
                        event.accepted = true
                        root.pauseModel.commitRewindWindow()
                    } else if (event.key === Qt.Key_Escape || event.key === Qt.Key_Backspace) {
                        event.accepted = true
                        root.closed()
                    } else if (event.key === Qt.Key_PageUp) {
                        event.accepted = true
                        root.pauseModel.strideRewindWindow(-1, false)
                    } else if (event.key === Qt.Key_PageDown) {
                        event.accepted = true
                        root.pauseModel.strideRewindWindow(1, false)
                    } else if (event.key === Qt.Key_Home) {
                        event.accepted = true
                        root.pauseModel.strideRewindWindow(-1, true)
                    } else if (event.key === Qt.Key_End) {
                        event.accepted = true
                        root.pauseModel.strideRewindWindow(1, true)
                    }
                }
            }
        }

        Rectangle {
            anchors.fill: parent
            color: ThemeInk.scrimDialog
            MouseArea {
                anchors.fill: parent
            }
        }

        Rectangle {
            id: windowCard
            objectName: "rewindWindow"
            anchors.centerIn: parent
            width: 1660 * root.boardUnit
            height: 940 * root.boardUnit
            radius: 26 * root.boardUnit
            color: Kit.Tokens.surface
            border.width: 1 * root.boardUnit
            border.color: ThemeInk.hairline

            Column {
                anchors.fill: parent
                anchors.margins: 32 * root.boardUnit
                spacing: 18 * root.boardUnit

                Item {
                    width: parent.width
                    height: 82 * root.boardUnit
                    Column {
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 4 * root.boardUnit
                        Row {
                            spacing: 14 * root.boardUnit
                            CardLine {
                                objectName: "rewindHeading"
                                unit: root.boardUnit
                                boardLine: true
                                text: root.win?.heading ?? ""
                                color: Kit.Tokens.textStrong
                                size: 32
                                weight: Font.DemiBold
                            }
                            CardLine {
                                objectName: "rewindGameTitle"
                                unit: root.boardUnit
                                boardLine: true
                                anchors.verticalCenter: parent.verticalCenter
                                text: root.win?.gameTitle ?? ""
                                color: ThemeInk.body
                                size: 27
                                weight: Font.Normal
                            }
                        }
                        CardLine {
                            objectName: "rewindBufferSummary"
                            unit: root.boardUnit
                            boardLine: true
                            text: root.win?.bufferSummary ?? ""
                            color: Kit.Tokens.muted
                            size: 27
                        }
                    }

                    Rectangle {
                        objectName: "rewindModePill"
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        height: 44 * root.boardUnit
                        width: modeWords.width + 32 * root.boardUnit
                        radius: 22 * root.boardUnit
                        color: (root.win?.holding ?? false) ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                        border.width: 1 * root.boardUnit
                        border.color: (root.win?.holding ?? false) ? Kit.Tokens.accent : ThemeInk.hairline
                        CardLine {
                            id: modeWords
                            unit: root.boardUnit
                            boardLine: true
                            anchors.centerIn: parent
                            text: root.win?.modeLabel ?? ""
                            color: (root.win?.holding ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                            size: 27
                            weight: Font.DemiBold
                        }
                    }
                }

                Item {
                    width: parent.width
                    height: 450 * root.boardUnit
                    Row {
                        anchors.centerIn: parent
                        spacing: 24 * root.boardUnit
                        height: parent.height

                        Rectangle {
                            id: prevPeek
                            objectName: "rewindPrevPeek"
                            anchors.verticalCenter: parent.verticalCenter
                            width: 280 * root.boardUnit
                            height: 260 * root.boardUnit
                            radius: 16 * root.boardUnit
                            opacity: (root.win?.prevAvailable ?? false) ? 0.92 : 0.35
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * root.boardUnit
                            border.color: ThemeInk.hairline
                            Column {
                                anchors.fill: parent
                                anchors.margins: 12 * root.boardUnit
                                spacing: 8 * root.boardUnit
                                CardLine {
                                    unit: root.boardUnit
                                    boardLine: true
                                    text: root.win?.labels?.prevTag ?? ""
                                    color: Kit.Tokens.muted
                                    size: 27
                                    weight: Font.DemiBold
                                }
                                Rectangle {
                                    width: parent.width
                                    height: 148 * root.boardUnit
                                    radius: 10 * root.boardUnit
                                    color: Kit.Tokens.surface
                                    clip: true
                                    Image {
                                        anchors.fill: parent
                                        visible: (root.win?.prevPicture ?? "").length > 0 && prevImg.status !== Image.Error
                                        id: prevImg
                                        source: root.win?.prevPicture ?? ""
                                        fillMode: Image.PreserveAspectFit
                                        asynchronous: true
                                    }
                                }
                                CardLine {
                                    unit: root.boardUnit
                                    boardLine: true
                                    text: root.win?.prevLabel ?? ""
                                    color: Kit.Tokens.textStrong
                                    size: 27
                                    weight: Font.DemiBold
                                }
                            }
                            MouseArea {
                                anchors.fill: parent
                                enabled: root.win?.prevAvailable ?? false
                                onClicked: root.pauseModel.stepRewindWindow(-1, false)
                            }
                        }

                        Rectangle {
                            id: mainStage
                            objectName: "rewindMainFrame"
                            width: 820 * root.boardUnit
                            height: 450 * root.boardUnit
                            radius: 18 * root.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: 2 * root.boardUnit
                            border.color: Kit.Tokens.accent
                            clip: true
                            Item {
                                id: stageBadges
                                x: 14 * root.boardUnit
                                y: 10 * root.boardUnit
                                width: parent.width - 28 * root.boardUnit
                                height: 38 * root.boardUnit
                                Rectangle {
                                    objectName: "rewindTimeBadge"
                                    anchors.left: parent.left
                                    anchors.verticalCenter: parent.verticalCenter
                                    height: 38 * root.boardUnit
                                    width: timeBadgeText.width + 24 * root.boardUnit
                                    radius: 19 * root.boardUnit
                                    color: (root.win?.isNow ?? false) ? Kit.Tokens.success : Kit.Tokens.surface
                                    CardLine {
                                        id: timeBadgeText
                                        objectName: "rewindTimeBadgeText"
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.win?.timeBadge ?? ""
                                        color: (root.win?.isNow ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                        size: 27
                                        weight: Font.DemiBold
                                    }
                                }
                                Rectangle {
                                    objectName: "rewindFrameBadge"
                                    anchors.right: parent.right
                                    anchors.verticalCenter: parent.verticalCenter
                                    height: 38 * root.boardUnit
                                    width: frameBadgeText.width + 24 * root.boardUnit
                                    radius: 19 * root.boardUnit
                                    color: Kit.Tokens.surface
                                    CardLine {
                                        id: frameBadgeText
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.win?.frameBadge ?? ""
                                        color: Kit.Tokens.textStrong
                                        size: 27
                                    }
                                }
                            }
                            Item {
                                anchors.top: stageBadges.bottom
                                anchors.topMargin: 6 * root.boardUnit
                                anchors.bottom: parent.bottom
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.margins: 4 * root.boardUnit
                                Image {
                                    id: mainImg
                                    objectName: "rewindMainPicture"
                                    anchors.fill: parent
                                    visible: (root.win?.mainPicture ?? "").length > 0 && mainImg.status !== Image.Error
                                    source: root.win?.mainPicture ?? ""
                                    fillMode: Image.PreserveAspectFit
                                    asynchronous: true
                                }
                                CardLine {
                                    objectName: "rewindNoPictureFallback"
                                    anchors.centerIn: parent
                                    visible: (root.win?.mainPicture ?? "").length === 0 || mainImg.status === Image.Error
                                    unit: root.boardUnit
                                    boardLine: true
                                    text: root.win?.labels?.noPicture ?? ""
                                    color: Kit.Tokens.muted
                                    size: 27
                                }
                            }
                        }

                        Rectangle {
                            id: nextPeek
                            objectName: "rewindNextPeek"
                            anchors.verticalCenter: parent.verticalCenter
                            width: 280 * root.boardUnit
                            height: 260 * root.boardUnit
                            radius: 16 * root.boardUnit
                            opacity: (root.win?.nextAvailable ?? false) ? 0.92 : 0.35
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * root.boardUnit
                            border.color: ThemeInk.hairline
                            Column {
                                anchors.fill: parent
                                anchors.margins: 12 * root.boardUnit
                                spacing: 8 * root.boardUnit
                                CardLine {
                                    unit: root.boardUnit
                                    boardLine: true
                                    text: root.win?.labels?.nextTag ?? ""
                                    color: Kit.Tokens.muted
                                    size: 27
                                    weight: Font.DemiBold
                                }
                                Rectangle {
                                    width: parent.width
                                    height: 148 * root.boardUnit
                                    radius: 10 * root.boardUnit
                                    color: Kit.Tokens.surface
                                    clip: true
                                    Image {
                                        id: nextImg
                                        anchors.fill: parent
                                        visible: (root.win?.nextPicture ?? "").length > 0 && nextImg.status !== Image.Error
                                        source: root.win?.nextPicture ?? ""
                                        fillMode: Image.PreserveAspectFit
                                        asynchronous: true
                                    }
                                }
                                CardLine {
                                    unit: root.boardUnit
                                    boardLine: true
                                    text: root.win?.nextLabel ?? ""
                                    color: Kit.Tokens.textStrong
                                    size: 27
                                    weight: Font.DemiBold
                                }
                            }
                            MouseArea {
                                anchors.fill: parent
                                enabled: root.win?.nextAvailable ?? false
                                onClicked: root.pauseModel.stepRewindWindow(1, false)
                            }
                        }
                    }
                }

                Column {
                    width: parent.width
                    spacing: 10 * root.boardUnit
                    Item {
                        width: parent.width
                        height: 34 * root.boardUnit
                        CardLine {
                            unit: root.boardUnit
                            boardLine: true
                            anchors.left: parent.left
                            anchors.verticalCenter: parent.verticalCenter
                            text: root.win?.oldestLabel ?? ""
                            color: Kit.Tokens.muted
                            size: 27
                        }
                        CardLine {
                            unit: root.boardUnit
                            boardLine: true
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            text: root.win?.newestLabel ?? ""
                            color: Kit.Tokens.success
                            size: 27
                            weight: Font.DemiBold
                        }
                    }

                    Item {
                        id: scrubTrack
                        objectName: "rewindScrubTrack"
                        width: parent.width
                        height: 20 * root.boardUnit
                        readonly property real progress: root.frameCount > 1 ? root.frameAt / (root.frameCount - 1) : 1
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width
                            height: 8 * root.boardUnit
                            radius: 4 * root.boardUnit
                            color: ThemeInk.track
                        }
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            width: scrubTrack.width * scrubTrack.progress
                            height: 8 * root.boardUnit
                            radius: 4 * root.boardUnit
                            color: Kit.Tokens.accent
                        }
                        Rectangle {
                            width: 18 * root.boardUnit
                            height: 18 * root.boardUnit
                            radius: 9 * root.boardUnit
                            x: Math.max(0, Math.min(scrubTrack.width - width, scrubTrack.width * scrubTrack.progress - width / 2))
                            anchors.verticalCenter: parent.verticalCenter
                            color: Kit.Tokens.accent
                            border.width: 2 * root.boardUnit
                            border.color: Kit.Tokens.surface
                        }
                        MouseArea {
                            anchors.fill: parent
                            onPressed: (mouse) => root.pauseModel.selectRewindIndex(Math.round((mouse.x / scrubTrack.width) * Math.max(0, root.frameCount - 1)))
                            onPositionChanged: (mouse) => {
                                if (pressed)
                                    root.pauseModel.selectRewindIndex(Math.round((mouse.x / scrubTrack.width) * Math.max(0, root.frameCount - 1)))
                            }
                        }
                    }

                    Row {
                        id: filmstripRow
                        objectName: "rewindFilmstrip"
                        width: parent.width
                        height: 104 * root.boardUnit
                        spacing: 8 * root.boardUnit
                        Repeater {
                            model: root.win ? root.win.filmstrip : null
                            Rectangle {
                                id: thumb
                                required property int index
                                required property var modelData
                                objectName: "rewindThumb." + thumb.index
                                width: Math.max(40 * root.boardUnit, (filmstripRow.width - Math.max(0, ((root.win?.filmstrip?.length ?? 1) - 1)) * filmstripRow.spacing) / Math.max(1, root.win?.filmstrip?.length ?? 1))
                                height: 104 * root.boardUnit
                                radius: 10 * root.boardUnit
                                color: Kit.Tokens.inputSurface
                                border.width: (thumb.modelData.active ? 2 : 1) * root.boardUnit
                                border.color: thumb.modelData.active ? Kit.Tokens.accent : ThemeInk.hairline
                                Column {
                                    anchors.fill: parent
                                    anchors.margins: 4 * root.boardUnit
                                    spacing: 4 * root.boardUnit
                                    Rectangle {
                                        width: parent.width
                                        height: 56 * root.boardUnit
                                        radius: 6 * root.boardUnit
                                        color: Kit.Tokens.surface
                                        clip: true
                                        Image {
                                            id: thumbImg
                                            anchors.fill: parent
                                            visible: thumb.modelData.picture.length > 0 && thumbImg.status !== Image.Error
                                            source: thumb.modelData.picture
                                            fillMode: Image.PreserveAspectCrop
                                            asynchronous: true
                                        }
                                    }
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.horizontalCenter: parent.horizontalCenter
                                        text: thumb.modelData.label
                                        color: thumb.modelData.active ? Kit.Tokens.accent : Kit.Tokens.muted
                                        size: 27
                                        weight: thumb.modelData.active ? Font.DemiBold : Font.Normal
                                    }
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    onClicked: root.pauseModel.selectRewindIndex(thumb.modelData.index)
                                }
                            }
                        }
                    }
                }

                Item {
                    width: parent.width
                    height: 54 * root.boardUnit
                    CardLine {
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - footerButtons.width - 16 * root.boardUnit
                        unit: root.boardUnit
                        boardLine: true
                        text: root.win?.labels?.hintBar ?? ""
                        color: Kit.Tokens.muted
                        size: 27
                        wrapMode: Text.WordWrap
                    }
                    Row {
                        id: footerButtons
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 12 * root.boardUnit

                        Rectangle {
                            objectName: "rewindHoldBtn"
                            width: 196 * root.boardUnit
                            height: 46 * root.boardUnit
                            radius: 23 * root.boardUnit
                            color: holdArea.pressed ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                            border.width: 1 * root.boardUnit
                            border.color: ThemeInk.hairline
                            CardLine {
                                unit: root.boardUnit
                                boardLine: true
                                anchors.centerIn: parent
                                text: root.win?.labels?.holdRewind ?? ""
                                color: holdArea.pressed ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                size: 27
                                weight: Font.DemiBold
                            }
                            Timer {
                                interval: 110
                                repeat: true
                                running: holdArea.pressed
                                onTriggered: root.pauseModel.stepRewindWindow(-1, true)
                            }
                            MouseArea {
                                id: holdArea
                                anchors.fill: parent
                                onPressed: root.pauseModel.stepRewindWindow(-1, true)
                                onReleased: root.pauseModel.setRewindHolding(false)
                                onCanceled: root.pauseModel.setRewindHolding(false)
                            }
                        }

                        Rectangle {
                            objectName: "rewindStepBackBtn"
                            width: 68 * root.boardUnit
                            height: 46 * root.boardUnit
                            radius: 23 * root.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * root.boardUnit
                            border.color: ThemeInk.hairline
                            opacity: (root.win?.canBack ?? false) ? 1.0 : 0.4
                            CardLine {
                                unit: root.boardUnit
                                boardLine: true
                                anchors.centerIn: parent
                                text: root.win?.labels?.stepBack ?? ""
                                color: Kit.Tokens.textStrong
                                size: 27
                                weight: Font.DemiBold
                            }
                            MouseArea {
                                anchors.fill: parent
                                enabled: root.win?.canBack ?? false
                                onClicked: root.pauseModel.stepRewindWindow(-1, false)
                            }
                        }

                        Rectangle {
                            objectName: "rewindStepFwdBtn"
                            width: 68 * root.boardUnit
                            height: 46 * root.boardUnit
                            radius: 23 * root.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * root.boardUnit
                            border.color: ThemeInk.hairline
                            opacity: (root.win?.canForward ?? false) ? 1.0 : 0.4
                            CardLine {
                                unit: root.boardUnit
                                boardLine: true
                                anchors.centerIn: parent
                                text: root.win?.labels?.stepForward ?? ""
                                color: Kit.Tokens.textStrong
                                size: 27
                                weight: Font.DemiBold
                            }
                            MouseArea {
                                anchors.fill: parent
                                enabled: root.win?.canForward ?? false
                                onClicked: root.pauseModel.stepRewindWindow(1, false)
                            }
                        }

                        Rectangle {
                            objectName: "rewindBackBtn"
                            width: 120 * root.boardUnit
                            height: 46 * root.boardUnit
                            radius: 23 * root.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * root.boardUnit
                            border.color: ThemeInk.hairline
                            CardLine {
                                unit: root.boardUnit
                                boardLine: true
                                anchors.centerIn: parent
                                text: root.win?.labels?.back ?? ""
                                color: Kit.Tokens.textStrong
                                size: 27
                                weight: Font.DemiBold
                            }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: root.closed()
                            }
                        }

                        Rectangle {
                            objectName: "rewindCommitBtn"
                            width: 244 * root.boardUnit
                            height: 46 * root.boardUnit
                            radius: 23 * root.boardUnit
                            color: Kit.Tokens.accent
                            CardLine {
                                unit: root.boardUnit
                                boardLine: true
                                anchors.centerIn: parent
                                text: root.win?.labels?.commit ?? ""
                                color: Kit.Tokens.overAccent
                                size: 27
                                weight: Font.DemiBold
                            }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: root.pauseModel.commitRewindWindow()
                            }
                        }
                    }
                }
            }
        }
    }
}
