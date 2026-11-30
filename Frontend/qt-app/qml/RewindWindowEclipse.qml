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
                    } else if (event.key === Qt.Key_S) {
                        event.accepted = true
                        root.pauseModel.saveRewindToSlot()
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
            width: Math.min(1620 * root.boardUnit, canvas.width - 64 * root.boardUnit)
            height: Math.min(920 * root.boardUnit, canvas.height - 64 * root.boardUnit)
            radius: 24 * root.boardUnit
            color: Kit.Tokens.surface
            border.width: 1 * root.boardUnit
            border.color: ThemeInk.hairline

            Column {
                anchors.fill: parent
                anchors.margins: 26 * root.boardUnit
                spacing: 16 * root.boardUnit

                // Header telemetry strip.
                Item {
                    width: parent.width
                    height: 44 * root.boardUnit
                    Row {
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 10 * root.boardUnit
                        CardLine {
                            objectName: "rewindHeading"
                            anchors.verticalCenter: parent.verticalCenter
                            unit: root.boardUnit
                            boardLine: true
                            text: root.win?.windowTitle ?? ""
                            color: Kit.Tokens.textStrong
                            size: 22
                            weight: Font.Bold
                        }
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            height: 28 * root.boardUnit
                            width: bufWords.width + 20 * root.boardUnit
                            radius: 14 * root.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * root.boardUnit
                            border.color: ThemeInk.hairline
                            CardLine {
                                id: bufWords
                                objectName: "rewindBufferSummary"
                                unit: root.boardUnit
                                boardLine: true
                                anchors.centerIn: parent
                                text: root.win?.bufferSummary ?? ""
                                color: Kit.Tokens.muted
                                size: 12
                                weight: Font.Medium
                            }
                        }
                    }

                    Row {
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 8 * root.boardUnit
                        Rectangle {
                            objectName: "rewindModePill"
                            anchors.verticalCenter: parent.verticalCenter
                            height: 30 * root.boardUnit
                            width: modeWords.width + 22 * root.boardUnit
                            radius: 15 * root.boardUnit
                            color: (root.win?.holding ?? false) ? Kit.Tokens.accent : Qt.alpha(Kit.Tokens.success, 0.16)
                            border.width: 1 * root.boardUnit
                            border.color: (root.win?.holding ?? false) ? Kit.Tokens.accent : Qt.alpha(Kit.Tokens.success, 0.5)
                            CardLine {
                                id: modeWords
                                unit: root.boardUnit
                                boardLine: true
                                anchors.centerIn: parent
                                text: root.win?.modeLabel ?? ""
                                color: (root.win?.holding ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.success
                                size: 12
                                weight: Font.Bold
                            }
                        }
                        Rectangle {
                            objectName: "rewindStateBadge"
                            anchors.verticalCenter: parent.verticalCenter
                            height: 30 * root.boardUnit
                            width: stateWords.width + 22 * root.boardUnit
                            radius: 15 * root.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * root.boardUnit
                            border.color: ThemeInk.hairline
                            CardLine {
                                id: stateWords
                                unit: root.boardUnit
                                boardLine: true
                                anchors.centerIn: parent
                                text: root.win?.stateBadge ?? ""
                                color: Kit.Tokens.textStrong
                                family: Kit.Tokens.faceCode
                                size: 12
                                weight: Font.DemiBold
                            }
                        }
                    }
                }

                // Preview stage: Earlier peek | Main viewport with HUD pills | Later peek.
                Item {
                    width: parent.width
                    height: 480 * root.boardUnit
                    Row {
                        anchors.centerIn: parent
                        spacing: 26 * root.boardUnit
                        height: parent.height

                        Rectangle {
                            id: prevPeek
                            objectName: "rewindPrevPeek"
                            anchors.verticalCenter: parent.verticalCenter
                            width: 244 * root.boardUnit
                            height: 220 * root.boardUnit
                            radius: 14 * root.boardUnit
                            opacity: (root.win?.prevAvailable ?? false) ? 0.92 : 0.35
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * root.boardUnit
                            border.color: ThemeInk.hairline
                            Column {
                                anchors.fill: parent
                                anchors.margins: 10 * root.boardUnit
                                spacing: 6 * root.boardUnit
                                Item {
                                    width: parent.width
                                    height: 18 * root.boardUnit
                                    CardLine {
                                        anchors.left: parent.left
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: root.boardUnit
                                        boardLine: true
                                        text: root.win?.labels?.prevTag ?? ""
                                        color: Kit.Tokens.muted
                                        size: 11
                                        weight: Font.Bold
                                    }
                                    CardLine {
                                        anchors.right: parent.right
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: root.boardUnit
                                        boardLine: true
                                        text: root.win?.prevLabel ?? ""
                                        color: Kit.Tokens.muted
                                        family: Kit.Tokens.faceCode
                                        size: 11
                                    }
                                }
                                Rectangle {
                                    width: parent.width
                                    height: 144 * root.boardUnit
                                    radius: 8 * root.boardUnit
                                    color: ThemeInk.voidFill
                                    clip: true
                                    Image {
                                        id: prevImg
                                        anchors.fill: parent
                                        visible: (root.win?.prevPicture ?? "").length > 0 && prevImg.status !== Image.Error
                                        source: root.win?.prevPicture ?? ""
                                        fillMode: Image.PreserveAspectFit
                                        asynchronous: true
                                    }
                                }
                                CardLine {
                                    unit: root.boardUnit
                                    boardLine: true
                                    width: parent.width
                                    text: root.win?.prevLabel ?? ""
                                    color: ThemeInk.body
                                    size: 12
                                    elide: Text.ElideRight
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
                            width: 780 * root.boardUnit
                            height: 472 * root.boardUnit
                            radius: 16 * root.boardUnit
                            color: ThemeInk.voidFill
                            border.width: 2 * root.boardUnit
                            border.color: Kit.Tokens.accent
                            clip: true
                            Image {
                                id: mainImg
                                objectName: "rewindMainPicture"
                                anchors.fill: parent
                                anchors.margins: 2 * root.boardUnit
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
                                size: 16
                            }
                            Rectangle {
                                objectName: "rewindTimeBadge"
                                anchors.left: parent.left
                                anchors.bottom: parent.bottom
                                anchors.margins: 14 * root.boardUnit
                                height: 30 * root.boardUnit
                                width: timeBadgeText.width + 24 * root.boardUnit
                                radius: 15 * root.boardUnit
                                color: Qt.rgba(7 / 255, 8 / 255, 15 / 255, 0.86)
                                border.width: 1 * root.boardUnit
                                border.color: Qt.alpha(Kit.Tokens.accent, 0.4)
                                CardLine {
                                    id: timeBadgeText
                                    objectName: "rewindTimeBadgeText"
                                    unit: root.boardUnit
                                    boardLine: true
                                    anchors.centerIn: parent
                                    text: root.win?.hudLine ?? (root.win?.timeBadge ?? "")
                                    color: (root.win?.isNow ?? false) ? Kit.Tokens.success : Kit.Tokens.accent
                                    family: Kit.Tokens.faceCode
                                    size: 13
                                    weight: Font.Bold
                                }
                            }
                            Rectangle {
                                objectName: "rewindFrameBadge"
                                anchors.right: parent.right
                                anchors.bottom: parent.bottom
                                anchors.margins: 14 * root.boardUnit
                                height: 30 * root.boardUnit
                                width: frameBadgeText.width + 24 * root.boardUnit
                                radius: 15 * root.boardUnit
                                color: Qt.rgba(7 / 255, 8 / 255, 15 / 255, 0.86)
                                border.width: 1 * root.boardUnit
                                border.color: ThemeInk.hairline
                                CardLine {
                                    id: frameBadgeText
                                    unit: root.boardUnit
                                    boardLine: true
                                    anchors.centerIn: parent
                                    text: root.win?.stateIndexBadge ?? (root.win?.frameBadge ?? "")
                                    color: Kit.Tokens.textStrong
                                    family: Kit.Tokens.faceCode
                                    size: 13
                                    weight: Font.DemiBold
                                }
                            }
                        }

                        Rectangle {
                            id: nextPeek
                            objectName: "rewindNextPeek"
                            anchors.verticalCenter: parent.verticalCenter
                            width: 244 * root.boardUnit
                            height: 220 * root.boardUnit
                            radius: 14 * root.boardUnit
                            opacity: (root.win?.nextAvailable ?? false) ? 0.92 : 0.35
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * root.boardUnit
                            border.color: ThemeInk.hairline
                            Column {
                                anchors.fill: parent
                                anchors.margins: 10 * root.boardUnit
                                spacing: 6 * root.boardUnit
                                Item {
                                    width: parent.width
                                    height: 18 * root.boardUnit
                                    CardLine {
                                        anchors.left: parent.left
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: root.boardUnit
                                        boardLine: true
                                        text: root.win?.labels?.nextTag ?? ""
                                        color: Kit.Tokens.muted
                                        size: 11
                                        weight: Font.Bold
                                    }
                                    CardLine {
                                        anchors.right: parent.right
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: root.boardUnit
                                        boardLine: true
                                        text: root.win?.nextLabel ?? ""
                                        color: Kit.Tokens.muted
                                        family: Kit.Tokens.faceCode
                                        size: 11
                                    }
                                }
                                Rectangle {
                                    width: parent.width
                                    height: 144 * root.boardUnit
                                    radius: 8 * root.boardUnit
                                    color: ThemeInk.voidFill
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
                                    width: parent.width
                                    text: root.win?.nextLabel ?? ""
                                    color: ThemeInk.body
                                    size: 12
                                    elide: Text.ElideRight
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

                // Interactive scrubbable timeline box.
                Rectangle {
                    width: parent.width
                    height: 186 * root.boardUnit
                    radius: 16 * root.boardUnit
                    color: ThemeInk.rowSurface
                    border.width: 1 * root.boardUnit
                    border.color: ThemeInk.hairline
                    Column {
                        anchors.fill: parent
                        anchors.margins: 14 * root.boardUnit
                        spacing: 10 * root.boardUnit
                        Item {
                            width: parent.width
                            height: 20 * root.boardUnit
                            CardLine {
                                unit: root.boardUnit
                                boardLine: true
                                anchors.left: parent.left
                                anchors.verticalCenter: parent.verticalCenter
                                text: root.win?.oldestLabel ?? ""
                                color: Kit.Tokens.muted
                                family: Kit.Tokens.faceCode
                                size: 12
                            }
                            CardLine {
                                unit: root.boardUnit
                                boardLine: true
                                anchors.centerIn: parent
                                text: root.win?.hudLine ?? ""
                                color: Kit.Tokens.accent
                                size: 13
                                weight: Font.Bold
                            }
                            CardLine {
                                unit: root.boardUnit
                                boardLine: true
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                text: root.win?.newestLabel ?? ""
                                color: Kit.Tokens.muted
                                family: Kit.Tokens.faceCode
                                size: 12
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
                            height: 94 * root.boardUnit
                            spacing: 6 * root.boardUnit
                            Repeater {
                                model: root.win ? root.win.filmstrip : null
                                Rectangle {
                                    id: thumb
                                    required property int index
                                    required property var modelData
                                    objectName: "rewindThumb." + thumb.index
                                    width: Math.max(40 * root.boardUnit, (filmstripRow.width - Math.max(0, ((root.win?.filmstrip?.length ?? 1) - 1)) * filmstripRow.spacing) / Math.max(1, root.win?.filmstrip?.length ?? 1))
                                    height: 94 * root.boardUnit
                                    radius: 9 * root.boardUnit
                                    color: Kit.Tokens.inputSurface
                                    border.width: (thumb.modelData.active ? 2 : 1) * root.boardUnit
                                    border.color: thumb.modelData.active ? Kit.Tokens.accent : ThemeInk.hairline
                                    Column {
                                        anchors.fill: parent
                                        anchors.margins: 4 * root.boardUnit
                                        spacing: 4 * root.boardUnit
                                        Rectangle {
                                            width: parent.width
                                            height: 62 * root.boardUnit
                                            radius: 6 * root.boardUnit
                                            color: ThemeInk.voidFill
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
                                            family: Kit.Tokens.faceCode
                                            size: 11
                                            weight: thumb.modelData.active ? Font.Bold : Font.Normal
                                        }
                                    }
                                    Rectangle {
                                        objectName: "rewindMilestone." + thumb.index
                                        visible: thumb.modelData.milestone ?? false
                                        anchors.top: parent.top
                                        anchors.right: parent.right
                                        anchors.margins: 5 * root.boardUnit
                                        width: 8 * root.boardUnit
                                        height: 8 * root.boardUnit
                                        radius: 4 * root.boardUnit
                                        color: Kit.Tokens.accent
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: root.pauseModel.selectRewindIndex(thumb.modelData.index)
                                    }
                                }
                            }
                        }
                    }
                }

                // Controls footer.
                Item {
                    width: parent.width
                    height: 42 * root.boardUnit
                    Row {
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 10 * root.boardUnit

                        Rectangle {
                            objectName: "rewindHoldBtn"
                            width: holdWords.width + 32 * root.boardUnit
                            height: 38 * root.boardUnit
                            radius: 19 * root.boardUnit
                            color: holdArea.pressed ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                            border.width: 1 * root.boardUnit
                            border.color: Qt.alpha(Kit.Tokens.accent, 0.45)
                            CardLine {
                                id: holdWords
                                unit: root.boardUnit
                                boardLine: true
                                anchors.centerIn: parent
                                text: root.win?.labels?.holdRewind ?? ""
                                color: holdArea.pressed ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                size: 13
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
                            width: stepBackWords.width + 26 * root.boardUnit
                            height: 38 * root.boardUnit
                            radius: 19 * root.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * root.boardUnit
                            border.color: ThemeInk.hairline
                            opacity: (root.win?.canBack ?? false) ? 1.0 : 0.4
                            CardLine {
                                id: stepBackWords
                                unit: root.boardUnit
                                boardLine: true
                                anchors.centerIn: parent
                                text: root.win?.labels?.stepBack ?? ""
                                color: Kit.Tokens.textStrong
                                size: 13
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
                            width: stepFwdWords.width + 26 * root.boardUnit
                            height: 38 * root.boardUnit
                            radius: 19 * root.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * root.boardUnit
                            border.color: ThemeInk.hairline
                            opacity: (root.win?.canForward ?? false) ? 1.0 : 0.4
                            CardLine {
                                id: stepFwdWords
                                unit: root.boardUnit
                                boardLine: true
                                anchors.centerIn: parent
                                text: root.win?.labels?.stepForward ?? ""
                                color: Kit.Tokens.textStrong
                                size: 13
                                weight: Font.DemiBold
                            }
                            MouseArea {
                                anchors.fill: parent
                                enabled: root.win?.canForward ?? false
                                onClicked: root.pauseModel.stepRewindWindow(1, false)
                            }
                        }

                        CardLine {
                            anchors.verticalCenter: parent.verticalCenter
                            unit: root.boardUnit
                            boardLine: true
                            text: root.win?.labels?.hintBar ?? ""
                            color: Kit.Tokens.muted
                            family: Kit.Tokens.faceCode
                            size: 12
                        }
                    }

                    Row {
                        id: footerButtons
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 10 * root.boardUnit

                        Rectangle {
                            objectName: "rewindSaveSlotBtn"
                            width: saveSlotWords.width + 30 * root.boardUnit
                            height: 38 * root.boardUnit
                            radius: 19 * root.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * root.boardUnit
                            border.color: ThemeInk.hairline
                            CardLine {
                                id: saveSlotWords
                                unit: root.boardUnit
                                boardLine: true
                                anchors.centerIn: parent
                                text: root.win?.labels?.saveSlot ?? ""
                                color: Kit.Tokens.textStrong
                                size: 13
                                weight: Font.DemiBold
                            }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: root.pauseModel.saveRewindToSlot()
                            }
                        }

                        Rectangle {
                            objectName: "rewindBackBtn"
                            width: backWords.width + 30 * root.boardUnit
                            height: 38 * root.boardUnit
                            radius: 19 * root.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * root.boardUnit
                            border.color: ThemeInk.hairline
                            CardLine {
                                id: backWords
                                unit: root.boardUnit
                                boardLine: true
                                anchors.centerIn: parent
                                text: root.win?.labels?.back ?? ""
                                color: Kit.Tokens.textStrong
                                size: 13
                                weight: Font.DemiBold
                            }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: root.closed()
                            }
                        }

                        Rectangle {
                            objectName: "rewindCommitBtn"
                            width: commitWords.width + 34 * root.boardUnit
                            height: 38 * root.boardUnit
                            radius: 19 * root.boardUnit
                            color: Kit.Tokens.accent
                            CardLine {
                                id: commitWords
                                unit: root.boardUnit
                                boardLine: true
                                anchors.centerIn: parent
                                text: root.win?.labels?.commit ?? ""
                                color: Kit.Tokens.overAccent
                                size: 13
                                weight: Font.Bold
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
