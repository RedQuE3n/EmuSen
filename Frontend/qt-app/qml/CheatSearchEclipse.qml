pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// In-game 3-zone Cheat Search workbench powered by DianaSh (Eclipse 2.0).
Kit.NormalizedCanvas {
    id: root
    objectName: "cheatSearchCanvas"
    required property CheatSearchModel searchModel
    property int padFamily: Kit.Families.Xbox
    readonly property real boardHeight: 1200
    readonly property real boardUnit: Kit.CanvasUnits.designHeight / root.boardHeight
    readonly property var v: root.searchModel.view

    Kit.Frame {
        id: frame
        objectName: "cheatSearchFrame"
        anchors.fill: parent
        focus: true
        form: Kit.Forms.BigScreen
        surfaceDrawn: false
        helpShown: false
        padFamily: root.padFamily
        controller.navigationShown: false
        Connections {
            target: frame.controller
            function onBackDeclined() { root.searchModel.backRequested() }
        }
        FocusScope {
            id: keyScope
            objectName: "cheatSearchFocus"
            anchors.fill: parent
            focus: true
            Component.onCompleted: forceActiveFocus()
            Keys.onPressed: (event) => {
                if (event.key === Qt.Key_Escape || event.key === Qt.Key_Back) {
                    event.accepted = true
                    root.searchModel.backRequested()
                } else if (event.key === Qt.Key_Y) {
                    event.accepted = true
                    root.searchModel.togglePadKind(0)
                } else if (event.key === Qt.Key_F5) {
                    event.accepted = true
                    root.searchModel.resumeRequested()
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
            id: stage
            objectName: "cheatSearchStage"
            anchors.centerIn: parent
            width: 1740 * root.boardUnit
            height: 1030 * root.boardUnit
            radius: 24 * root.boardUnit
            color: Kit.Tokens.surface
            border.width: 1 * root.boardUnit
            border.color: ThemeInk.hairline

            Column {
                anchors.fill: parent
                anchors.margins: 24 * root.boardUnit
                spacing: 14 * root.boardUnit

                Item {
                    width: parent.width
                    height: 58 * root.boardUnit
                    Row {
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 14 * root.boardUnit
                        Column {
                            spacing: 2 * root.boardUnit
                            CardLine {
                                objectName: "csTitle"
                                unit: root.boardUnit
                                boardLine: true
                                text: root.v?.labels?.title ?? ""
                                color: Kit.Tokens.textStrong
                                size: 28
                                weight: Font.DemiBold
                            }
                            CardLine {
                                objectName: "csSubtitle"
                                unit: root.boardUnit
                                boardLine: true
                                text: root.v?.labels?.subtitle ?? ""
                                color: Kit.Tokens.muted
                                size: 15
                            }
                        }
                        Rectangle {
                            objectName: "csHitsPill"
                            anchors.verticalCenter: parent.verticalCenter
                            height: 30 * root.boardUnit
                            width: hitsWords.width + 22 * root.boardUnit
                            radius: 15 * root.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * root.boardUnit
                            border.color: (root.v?.hasSearch ?? false) ? Kit.Tokens.accent : ThemeInk.hairline
                            CardLine {
                                id: hitsWords
                                unit: root.boardUnit
                                boardLine: true
                                anchors.centerIn: parent
                                text: root.v?.hitsBadge ?? ""
                                color: Kit.Tokens.textStrong
                                size: 14
                                weight: Font.DemiBold
                            }
                        }
                        Rectangle {
                            objectName: "csFrozenPill"
                            anchors.verticalCenter: parent.verticalCenter
                            height: 30 * root.boardUnit
                            width: frozenWords.width + 22 * root.boardUnit
                            radius: 15 * root.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * root.boardUnit
                            border.color: ThemeInk.hairline
                            CardLine {
                                id: frozenWords
                                unit: root.boardUnit
                                boardLine: true
                                anchors.centerIn: parent
                                text: root.v?.frozenBadge ?? ""
                                color: ThemeInk.body
                                size: 14
                            }
                        }
                        Rectangle {
                            objectName: "csSavedPill"
                            anchors.verticalCenter: parent.verticalCenter
                            height: 30 * root.boardUnit
                            width: savedWords.width + 22 * root.boardUnit
                            radius: 15 * root.boardUnit
                            color: ThemeInk.successFill
                            CardLine {
                                id: savedWords
                                unit: root.boardUnit
                                boardLine: true
                                anchors.centerIn: parent
                                text: root.v?.savedCheatsBadge ?? ""
                                color: Kit.Tokens.success
                                size: 14
                                weight: Font.DemiBold
                            }
                        }
                    }

                    Row {
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 10 * root.boardUnit
                        Rectangle {
                            objectName: "csResumeBtn"
                            width: resumeLbl.width + 32 * root.boardUnit
                            height: 40 * root.boardUnit
                            radius: 20 * root.boardUnit
                            color: Qt.alpha(Kit.Tokens.success, 0.22)
                            border.width: 1 * root.boardUnit
                            border.color: Kit.Tokens.success
                            CardLine {
                                id: resumeLbl
                                unit: root.boardUnit
                                boardLine: true
                                anchors.centerIn: parent
                                text: root.v?.labels?.resumeBtn ?? ""
                                color: Kit.Tokens.textStrong
                                size: 15
                                weight: Font.DemiBold
                            }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: root.searchModel.resumeRequested()
                            }
                        }
                        Rectangle {
                            objectName: "csBackBtn"
                            width: backLbl.width + 28 * root.boardUnit
                            height: 40 * root.boardUnit
                            radius: 20 * root.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * root.boardUnit
                            border.color: ThemeInk.hairline
                            CardLine {
                                id: backLbl
                                unit: root.boardUnit
                                boardLine: true
                                anchors.centerIn: parent
                                text: root.v?.labels?.backBtn ?? ""
                                color: Kit.Tokens.textStrong
                                size: 15
                                weight: Font.DemiBold
                            }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: root.searchModel.backRequested()
                            }
                        }
                    }
                }

                Rectangle {
                    visible: (root.v?.errorText ?? "").length > 0 || (root.v?.noticeText ?? "").length > 0
                    width: parent.width
                    height: 32 * root.boardUnit
                    radius: 10 * root.boardUnit
                    color: (root.v?.errorText ?? "").length > 0 ? ThemeInk.errorFill : ThemeInk.successFill
                    CardLine {
                        anchors.left: parent.left
                        anchors.leftMargin: 14 * root.boardUnit
                        anchors.verticalCenter: parent.verticalCenter
                        unit: root.boardUnit
                        boardLine: true
                        text: (root.v?.errorText ?? "").length > 0 ? (root.v?.errorText ?? "") : (root.v?.noticeText ?? "")
                        color: (root.v?.errorText ?? "").length > 0 ? Kit.Tokens.error : Kit.Tokens.success
                        size: 14
                        weight: Font.DemiBold
                    }
                }

                Row {
                    width: parent.width
                    height: stage.height - 154 * root.boardUnit - ((root.v?.errorText ?? "").length > 0 || (root.v?.noticeText ?? "").length > 0 ? 46 * root.boardUnit : 0)
                    spacing: 18 * root.boardUnit

                    // Left Zone: Scan Controls + Keypad
                    Rectangle {
                        objectName: "csQueryCol"
                        width: 416 * root.boardUnit
                        height: parent.height
                        radius: 16 * root.boardUnit
                        color: Kit.Tokens.inputSurface
                        border.width: 1 * root.boardUnit
                        border.color: ThemeInk.hairline

                        Column {
                            anchors.fill: parent
                            anchors.margins: 16 * root.boardUnit
                            spacing: 10 * root.boardUnit

                            CardLine {
                                unit: root.boardUnit
                                boardLine: true
                                text: root.v?.labels?.modeHeader ?? ""
                                color: Kit.Tokens.muted
                                size: 12
                                weight: Font.DemiBold
                            }
                            Row {
                                width: parent.width
                                height: 34 * root.boardUnit
                                spacing: 6 * root.boardUnit
                                Rectangle {
                                    objectName: "csModeValue"
                                    width: (parent.width - 12 * root.boardUnit) / 3
                                    height: parent.height
                                    radius: 9 * root.boardUnit
                                    color: (root.v?.isModeValue ?? true) ? Kit.Tokens.accent : Kit.Tokens.surface
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.v?.labels?.modeValue ?? ""
                                        color: (root.v?.isModeValue ?? true) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                        size: 13
                                        weight: Font.DemiBold
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: root.searchModel.setModeKind(0)
                                    }
                                }
                                Rectangle {
                                    objectName: "csModeAob"
                                    width: (parent.width - 12 * root.boardUnit) / 3
                                    height: parent.height
                                    radius: 9 * root.boardUnit
                                    color: (root.v?.isModeAob ?? false) ? Kit.Tokens.accent : Kit.Tokens.surface
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.v?.labels?.modeAob ?? ""
                                        color: (root.v?.isModeAob ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                        size: 13
                                        weight: Font.DemiBold
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: root.searchModel.setModeKind(1)
                                    }
                                }
                                Rectangle {
                                    objectName: "csModePointer"
                                    width: (parent.width - 12 * root.boardUnit) / 3
                                    height: parent.height
                                    radius: 9 * root.boardUnit
                                    color: (root.v?.isModePointer ?? false) ? Kit.Tokens.accent : Kit.Tokens.surface
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.v?.labels?.modePointer ?? ""
                                        color: (root.v?.isModePointer ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                        size: 13
                                        weight: Font.DemiBold
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: root.searchModel.setModeKind(2)
                                    }
                                }
                            }

                            CardLine {
                                unit: root.boardUnit
                                boardLine: true
                                text: root.v?.labels?.formatHeader ?? ""
                                color: Kit.Tokens.muted
                                size: 12
                                weight: Font.DemiBold
                            }
                            Row {
                                width: parent.width
                                height: 30 * root.boardUnit
                                spacing: 6 * root.boardUnit
                                Rectangle {
                                    objectName: "csSpaceBtn"
                                    width: parent.width - 88 * root.boardUnit
                                    height: parent.height
                                    radius: 8 * root.boardUnit
                                    color: Kit.Tokens.surface
                                    border.width: 1 * root.boardUnit
                                    border.color: ThemeInk.hairline
                                    CardLine {
                                        anchors.left: parent.left
                                        anchors.leftMargin: 10 * root.boardUnit
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: parent.width - 20 * root.boardUnit
                                        elide: Text.ElideRight
                                        unit: root.boardUnit
                                        boardLine: true
                                        text: root.v?.spaceLabel ?? ""
                                        color: Kit.Tokens.textStrong
                                        size: 13
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: root.searchModel.cycleSpace()
                                    }
                                }
                                Rectangle {
                                    width: 82 * root.boardUnit
                                    height: parent.height
                                    radius: 8 * root.boardUnit
                                    color: (root.v?.showAllSpaces ?? false) ? Kit.Tokens.accent : Kit.Tokens.surface
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.v?.labels?.showAllSpaces ?? ""
                                        color: (root.v?.showAllSpaces ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.muted
                                        size: 12
                                        weight: Font.DemiBold
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: root.searchModel.toggleShowAllSpaces()
                                    }
                                }
                            }

                            Row {
                                width: parent.width
                                height: 30 * root.boardUnit
                                spacing: 6 * root.boardUnit
                                visible: root.v?.isModeValue ?? true
                                Rectangle {
                                    width: 68 * root.boardUnit
                                    height: parent.height
                                    radius: 8 * root.boardUnit
                                    opacity: (root.v?.isFloat ?? false) ? 0.35 : 1.0
                                    color: (root.v?.width ?? 2) === 1 ? Kit.Tokens.accent : Kit.Tokens.surface
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.v?.labels?.width8 ?? ""
                                        color: (root.v?.width ?? 2) === 1 ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                        size: 13
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        enabled: !(root.v?.isFloat ?? false)
                                        onClicked: root.searchModel.setWidth(1)
                                    }
                                }
                                Rectangle {
                                    width: 72 * root.boardUnit
                                    height: parent.height
                                    radius: 8 * root.boardUnit
                                    opacity: (root.v?.isFloat ?? false) ? 0.35 : 1.0
                                    color: (root.v?.width ?? 2) === 2 ? Kit.Tokens.accent : Kit.Tokens.surface
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.v?.labels?.width16 ?? ""
                                        color: (root.v?.width ?? 2) === 2 ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                        size: 13
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        enabled: !(root.v?.isFloat ?? false)
                                        onClicked: root.searchModel.setWidth(2)
                                    }
                                }
                                Rectangle {
                                    width: 72 * root.boardUnit
                                    height: parent.height
                                    radius: 8 * root.boardUnit
                                    color: (root.v?.width ?? 2) === 4 ? Kit.Tokens.accent : Kit.Tokens.surface
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.v?.labels?.width32 ?? ""
                                        color: (root.v?.width ?? 2) === 4 ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                        size: 13
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: root.searchModel.setWidth(4)
                                    }
                                }
                                Rectangle {
                                    width: 78 * root.boardUnit
                                    height: parent.height
                                    radius: 8 * root.boardUnit
                                    color: Kit.Tokens.surface
                                    border.width: 1 * root.boardUnit
                                    border.color: ThemeInk.hairline
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: (root.v?.aligned ?? true) ? (root.v?.labels?.alignedOn ?? "") : (root.v?.labels?.alignedOff ?? "")
                                        color: Kit.Tokens.textStrong
                                        size: 12
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: root.searchModel.toggleAligned()
                                    }
                                }
                                Rectangle {
                                    width: 70 * root.boardUnit
                                    height: parent.height
                                    radius: 8 * root.boardUnit
                                    color: Kit.Tokens.surface
                                    border.width: 1 * root.boardUnit
                                    border.color: ThemeInk.hairline
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.v?.endianLabel ?? ""
                                        color: Kit.Tokens.textStrong
                                        size: 13
                                        weight: Font.DemiBold
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: root.searchModel.cycleEndian()
                                    }
                                }
                            }

                            Row {
                                width: parent.width
                                height: 30 * root.boardUnit
                                spacing: 6 * root.boardUnit
                                visible: root.v?.isModeValue ?? true
                                Rectangle {
                                    width: 82 * root.boardUnit
                                    height: parent.height
                                    radius: 8 * root.boardUnit
                                    color: (root.v?.isSignUnsigned ?? true) ? Kit.Tokens.accent : Kit.Tokens.surface
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.v?.labels?.signUnsigned ?? ""
                                        color: (root.v?.isSignUnsigned ?? true) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                        size: 12
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: root.searchModel.setSignKind(0)
                                    }
                                }
                                Rectangle {
                                    width: 72 * root.boardUnit
                                    height: parent.height
                                    radius: 8 * root.boardUnit
                                    color: (root.v?.isSignSigned ?? false) ? Kit.Tokens.accent : Kit.Tokens.surface
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.v?.labels?.signSigned ?? ""
                                        color: (root.v?.isSignSigned ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                        size: 12
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: root.searchModel.setSignKind(1)
                                    }
                                }
                                Rectangle {
                                    width: 68 * root.boardUnit
                                    height: parent.height
                                    radius: 8 * root.boardUnit
                                    color: (root.v?.isSignFloat ?? false) ? Kit.Tokens.accent : Kit.Tokens.surface
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.v?.labels?.signFloat ?? ""
                                        color: (root.v?.isSignFloat ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                        size: 12
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: root.searchModel.setSignKind(2)
                                    }
                                }
                                Rectangle {
                                    width: 68 * root.boardUnit
                                    height: parent.height
                                    radius: 8 * root.boardUnit
                                    color: (root.v?.isBaseDec ?? true) ? Kit.Tokens.accent : Kit.Tokens.surface
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.v?.labels?.baseDec ?? ""
                                        color: (root.v?.isBaseDec ?? true) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                        size: 12
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: root.searchModel.setBaseKind(0)
                                    }
                                }
                                Rectangle {
                                    width: 68 * root.boardUnit
                                    height: parent.height
                                    radius: 8 * root.boardUnit
                                    opacity: (root.v?.isFloat ?? false) ? 0.35 : 1.0
                                    color: (root.v?.isBaseHex ?? false) ? Kit.Tokens.accent : Kit.Tokens.surface
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.v?.labels?.baseHex ?? ""
                                        color: (root.v?.isBaseHex ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                        size: 12
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        enabled: !(root.v?.isFloat ?? false)
                                        onClicked: root.searchModel.setBaseKind(1)
                                    }
                                }
                            }

                            CardLine {
                                visible: root.v?.isModeValue ?? true
                                unit: root.boardUnit
                                boardLine: true
                                text: root.v?.labels?.opHeader ?? ""
                                color: Kit.Tokens.muted
                                size: 12
                                weight: Font.DemiBold
                            }
                            Grid {
                                visible: root.v?.isModeValue ?? true
                                width: parent.width
                                columns: 3
                                spacing: 6 * root.boardUnit
                                Repeater {
                                    model: root.v ? root.v.ops : null
                                    Rectangle {
                                        id: opChip
                                        required property int index
                                        required property var modelData
                                        objectName: "csOp." + opChip.modelData.id
                                        width: (384 - 12) / 3 * root.boardUnit
                                        height: 30 * root.boardUnit
                                        radius: 8 * root.boardUnit
                                        opacity: opChip.modelData.enabled ? 1.0 : 0.35
                                        color: opChip.modelData.active ? Kit.Tokens.accent : Kit.Tokens.surface
                                        border.width: 1 * root.boardUnit
                                        border.color: opChip.modelData.active ? Kit.Tokens.accent : ThemeInk.hairline
                                        CardLine {
                                            unit: root.boardUnit
                                            boardLine: true
                                            anchors.centerIn: parent
                                            text: opChip.modelData.label
                                            color: opChip.modelData.active ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                            size: 12
                                            weight: opChip.modelData.active ? Font.DemiBold : Font.Normal
                                        }
                                        MouseArea {
                                            anchors.fill: parent
                                            enabled: opChip.modelData.enabled
                                            onClicked: root.searchModel.setOp(opChip.modelData.id)
                                        }
                                    }
                                }
                            }

                            // Value / Range inputs
                            Column {
                                visible: (root.v?.isModeValue ?? true) && !(root.v?.lockValue ?? false)
                                width: parent.width
                                spacing: 6 * root.boardUnit
                                Row {
                                    width: parent.width
                                    height: 36 * root.boardUnit
                                    spacing: 6 * root.boardUnit
                                    TextField {
                                        objectName: "csValueField"
                                        width: parent.width - 84 * root.boardUnit
                                        height: parent.height
                                        text: root.v?.valueText ?? ""
                                        placeholderText: root.v?.labels?.valuePlaceholder ?? ""
                                        color: Kit.Tokens.textStrong
                                        font.family: Kit.Tokens.faceText
                                        font.pixelSize: 15 * root.boardUnit
                                        background: Rectangle {
                                            radius: 8 * root.boardUnit
                                            color: Kit.Tokens.surface
                                            border.width: 1 * root.boardUnit
                                            border.color: ThemeInk.hairline
                                        }
                                        onTextEdited: root.searchModel.setValueText(text)
                                    }
                                    Rectangle {
                                        objectName: "csPadBtn"
                                        width: 78 * root.boardUnit
                                        height: parent.height
                                        radius: 8 * root.boardUnit
                                        color: (root.v?.padOpen ?? false) ? Kit.Tokens.accent : Kit.Tokens.surface
                                        border.width: 1 * root.boardUnit
                                        border.color: ThemeInk.hairline
                                        CardLine {
                                            unit: root.boardUnit
                                            boardLine: true
                                            anchors.centerIn: parent
                                            text: root.v?.labels?.padToggle ?? ""
                                            color: (root.v?.padOpen ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                            size: 12
                                            weight: Font.DemiBold
                                        }
                                        MouseArea {
                                            anchors.fill: parent
                                            onClicked: root.searchModel.togglePadKind(0)
                                        }
                                    }
                                }
                                TextField {
                                    objectName: "csHiField"
                                    visible: root.v?.needsHi ?? false
                                    width: parent.width
                                    height: 34 * root.boardUnit
                                    text: root.v?.hiText ?? ""
                                    placeholderText: root.v?.labels?.hiPlaceholder ?? ""
                                    color: Kit.Tokens.textStrong
                                    font.family: Kit.Tokens.faceText
                                    font.pixelSize: 15 * root.boardUnit
                                    background: Rectangle {
                                        radius: 8 * root.boardUnit
                                        color: Kit.Tokens.surface
                                        border.width: 1 * root.boardUnit
                                        border.color: ThemeInk.hairline
                                    }
                                    onTextEdited: root.searchModel.setHiText(text)
                                }
                            }

                            // AoB input
                            Row {
                                visible: root.v?.isModeAob ?? false
                                width: parent.width
                                height: 36 * root.boardUnit
                                spacing: 6 * root.boardUnit
                                TextField {
                                    objectName: "csAobField"
                                    width: parent.width - 84 * root.boardUnit
                                    height: parent.height
                                    text: root.v?.aobText ?? ""
                                    placeholderText: root.v?.labels?.aobPlaceholder ?? ""
                                    color: Kit.Tokens.textStrong
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: 14 * root.boardUnit
                                    background: Rectangle {
                                        radius: 8 * root.boardUnit
                                        color: Kit.Tokens.surface
                                        border.width: 1 * root.boardUnit
                                        border.color: ThemeInk.hairline
                                    }
                                    onTextEdited: root.searchModel.setAobText(text)
                                }
                                Rectangle {
                                    width: 78 * root.boardUnit
                                    height: parent.height
                                    radius: 8 * root.boardUnit
                                    color: (root.v?.padOpen ?? false) ? Kit.Tokens.accent : Kit.Tokens.surface
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.v?.labels?.padToggle ?? ""
                                        color: (root.v?.padOpen ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                        size: 12
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: root.searchModel.togglePadKind(2)
                                    }
                                }
                            }

                            // Pointer input
                            Row {
                                visible: root.v?.isModePointer ?? false
                                width: parent.width
                                height: 36 * root.boardUnit
                                spacing: 6 * root.boardUnit
                                TextField {
                                    objectName: "csPtrField"
                                    width: parent.width - 96 * root.boardUnit
                                    height: parent.height
                                    text: root.v?.ptrTargetText ?? ""
                                    placeholderText: root.v?.labels?.ptrTargetPlaceholder ?? ""
                                    color: Kit.Tokens.textStrong
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: 14 * root.boardUnit
                                    background: Rectangle {
                                        radius: 8 * root.boardUnit
                                        color: Kit.Tokens.surface
                                        border.width: 1 * root.boardUnit
                                        border.color: ThemeInk.hairline
                                    }
                                    onTextEdited: root.searchModel.setPtrTargetText(text)
                                }
                                TextField {
                                    objectName: "csPtrOffField"
                                    width: 90 * root.boardUnit
                                    height: parent.height
                                    text: root.v?.ptrMaxOffText ?? ""
                                    placeholderText: root.v?.labels?.ptrMaxOffPlaceholder ?? ""
                                    color: Kit.Tokens.textStrong
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: 14 * root.boardUnit
                                    background: Rectangle {
                                        radius: 8 * root.boardUnit
                                        color: Kit.Tokens.surface
                                        border.width: 1 * root.boardUnit
                                        border.color: ThemeInk.hairline
                                    }
                                    onTextEdited: root.searchModel.setPtrMaxOffText(text)
                                }
                            }

                            // Compact Hex/Dec Keypad
                            Grid {
                                objectName: "csKeypad"
                                visible: root.v?.padOpen ?? false
                                width: parent.width
                                columns: 5
                                spacing: 5 * root.boardUnit
                                Repeater {
                                    model: root.v ? root.v.padKeys : null
                                    Rectangle {
                                        id: kBtn
                                        required property int index
                                        required property var modelData
                                        objectName: "csPadKey." + kBtn.index
                                        width: (384 - 20) / 5 * root.boardUnit
                                        height: 32 * root.boardUnit
                                        radius: 7 * root.boardUnit
                                        opacity: kBtn.modelData.enabled ? 1.0 : 0.3
                                        color: Kit.Tokens.surface
                                        border.width: 1 * root.boardUnit
                                        border.color: ThemeInk.hairline
                                        CardLine {
                                            unit: root.boardUnit
                                            boardLine: true
                                            anchors.centerIn: parent
                                            text: kBtn.modelData.label
                                            color: Kit.Tokens.textStrong
                                            size: 14
                                            weight: Font.DemiBold
                                        }
                                        MouseArea {
                                            anchors.fill: parent
                                            enabled: kBtn.modelData.enabled
                                            onClicked: root.searchModel.pressPadKey(kBtn.modelData.key)
                                        }
                                    }
                                }
                            }

                            Row {
                                width: parent.width
                                height: 42 * root.boardUnit
                                spacing: 8 * root.boardUnit
                                Rectangle {
                                    objectName: "csScanBtn"
                                    width: parent.width - 148 * root.boardUnit
                                    height: parent.height
                                    radius: 21 * root.boardUnit
                                    color: Kit.Tokens.accent
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.v?.labels?.scanCta ?? ""
                                        color: Kit.Tokens.overAccent
                                        size: 15
                                        weight: Font.DemiBold
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: root.searchModel.runScan()
                                    }
                                }
                                Rectangle {
                                    objectName: "csUndoBtn"
                                    width: 68 * root.boardUnit
                                    height: parent.height
                                    radius: 21 * root.boardUnit
                                    opacity: (root.v?.canUndo ?? false) ? 1.0 : 0.4
                                    color: Kit.Tokens.surface
                                    border.width: 1 * root.boardUnit
                                    border.color: ThemeInk.hairline
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.v?.labels?.undoBtn ?? ""
                                        color: Kit.Tokens.textStrong
                                        size: 13
                                        weight: Font.DemiBold
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        enabled: root.v?.canUndo ?? false
                                        onClicked: root.searchModel.undoScan()
                                    }
                                }
                                Rectangle {
                                    objectName: "csResetBtn"
                                    width: 64 * root.boardUnit
                                    height: parent.height
                                    radius: 21 * root.boardUnit
                                    opacity: (root.v?.hasSearch ?? false) ? 1.0 : 0.4
                                    color: Kit.Tokens.surface
                                    border.width: 1 * root.boardUnit
                                    border.color: ThemeInk.hairline
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.v?.labels?.resetBtn ?? ""
                                        color: Kit.Tokens.textStrong
                                        size: 13
                                        weight: Font.DemiBold
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        enabled: root.v?.hasSearch ?? false
                                        onClicked: root.searchModel.resetScan()
                                    }
                                }
                            }
                        }
                    }

                    // Center Zone: Guide / Candidate Table + Inline Poke
                    Rectangle {
                        objectName: "csResultsCol"
                        width: 774 * root.boardUnit
                        height: parent.height
                        radius: 16 * root.boardUnit
                        color: Kit.Tokens.inputSurface
                        border.width: 1 * root.boardUnit
                        border.color: ThemeInk.hairline

                        Column {
                            anchors.fill: parent
                            anchors.margins: 16 * root.boardUnit
                            spacing: 10 * root.boardUnit

                            Item {
                                width: parent.width
                                height: 28 * root.boardUnit
                                CardLine {
                                    unit: root.boardUnit
                                    boardLine: true
                                    anchors.left: parent.left
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: root.v?.labels?.candidatesTitle ?? ""
                                    color: Kit.Tokens.textStrong
                                    size: 18
                                    weight: Font.DemiBold
                                }
                                CardLine {
                                    unit: root.boardUnit
                                    boardLine: true
                                    anchors.right: parent.right
                                    anchors.verticalCenter: parent.verticalCenter
                                    text: root.v?.lastCmd ?? ""
                                    color: Kit.Tokens.muted
                                    size: 12
                                    elide: Text.ElideRight
                                    width: 460 * root.boardUnit
                                }
                            }

                            // Pre-scan guide
                            Column {
                                objectName: "csGuideBox"
                                visible: !(root.v?.hasSearch ?? false) && (root.v?.hits?.length ?? 0) === 0
                                width: parent.width
                                spacing: 12 * root.boardUnit
                                Rectangle {
                                    width: parent.width
                                    height: 1 * root.boardUnit
                                    color: ThemeInk.hairline
                                }
                                CardLine {
                                    unit: root.boardUnit
                                    boardLine: true
                                    text: root.v?.labels?.guideTitle ?? ""
                                    color: Kit.Tokens.accent
                                    size: 20
                                    weight: Font.DemiBold
                                }
                                CardLine {
                                    unit: root.boardUnit
                                    boardLine: true
                                    width: parent.width
                                    wrapMode: Text.WordWrap
                                    text: root.v?.labels?.guideStep1 ?? ""
                                    color: Kit.Tokens.textStrong
                                    size: 16
                                }
                                CardLine {
                                    unit: root.boardUnit
                                    boardLine: true
                                    width: parent.width
                                    wrapMode: Text.WordWrap
                                    text: root.v?.labels?.guideStep2 ?? ""
                                    color: ThemeInk.body
                                    size: 16
                                }
                                CardLine {
                                    unit: root.boardUnit
                                    boardLine: true
                                    width: parent.width
                                    wrapMode: Text.WordWrap
                                    text: root.v?.labels?.guideStep3 ?? ""
                                    color: ThemeInk.body
                                    size: 16
                                }
                            }

                            // Inline Poke Editor
                            Rectangle {
                                objectName: "csPokeBar"
                                visible: root.v?.pokeOpen ?? false
                                width: parent.width
                                height: 46 * root.boardUnit
                                radius: 10 * root.boardUnit
                                color: Kit.Tokens.surface
                                border.width: 1 * root.boardUnit
                                border.color: Kit.Tokens.accent
                                Row {
                                    anchors.fill: parent
                                    anchors.margins: 8 * root.boardUnit
                                    spacing: 8 * root.boardUnit
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: root.v?.pokeAddr ?? ""
                                        color: Kit.Tokens.accent
                                        size: 14
                                        weight: Font.DemiBold
                                    }
                                    TextField {
                                        objectName: "csPokeField"
                                        width: 260 * root.boardUnit
                                        height: 30 * root.boardUnit
                                        text: root.v?.pokeText ?? ""
                                        placeholderText: root.v?.labels?.pokePlaceholder ?? ""
                                        color: Kit.Tokens.textStrong
                                        font.family: Kit.Tokens.faceCode
                                        font.pixelSize: 14 * root.boardUnit
                                        onTextEdited: root.searchModel.setPokeText(text)
                                    }
                                    Rectangle {
                                        objectName: "csPokeApplyBtn"
                                        width: 82 * root.boardUnit
                                        height: 30 * root.boardUnit
                                        radius: 8 * root.boardUnit
                                        color: Kit.Tokens.accent
                                        CardLine {
                                            unit: root.boardUnit
                                            boardLine: true
                                            anchors.centerIn: parent
                                            text: root.v?.labels?.pokeApply ?? ""
                                            color: Kit.Tokens.overAccent
                                            size: 13
                                            weight: Font.DemiBold
                                        }
                                        MouseArea {
                                            anchors.fill: parent
                                            onClicked: root.searchModel.applyPoke()
                                        }
                                    }
                                    Rectangle {
                                        width: 82 * root.boardUnit
                                        height: 30 * root.boardUnit
                                        radius: 8 * root.boardUnit
                                        color: ThemeInk.rowSurface
                                        CardLine {
                                            unit: root.boardUnit
                                            boardLine: true
                                            anchors.centerIn: parent
                                            text: root.v?.labels?.pokeCancel ?? ""
                                            color: Kit.Tokens.textStrong
                                            size: 13
                                        }
                                        MouseArea {
                                            anchors.fill: parent
                                            onClicked: root.searchModel.cancelPoke()
                                        }
                                    }
                                }
                            }

                            // Candidate table header + list
                            Row {
                                visible: (root.v?.hasSearch ?? false) || (root.v?.hits?.length ?? 0) > 0
                                width: parent.width
                                height: 24 * root.boardUnit
                                spacing: 8 * root.boardUnit
                                CardLine { unit: root.boardUnit; boardLine: true; width: 140 * root.boardUnit; text: root.v?.labels?.colAddress ?? ""; color: Kit.Tokens.muted; size: 12; weight: Font.DemiBold }
                                CardLine { unit: root.boardUnit; boardLine: true; width: 150 * root.boardUnit; text: root.v?.labels?.colCurrent ?? ""; color: Kit.Tokens.muted; size: 12; weight: Font.DemiBold }
                                CardLine { unit: root.boardUnit; boardLine: true; width: 140 * root.boardUnit; text: root.v?.labels?.colPrev ?? ""; color: Kit.Tokens.muted; size: 12; weight: Font.DemiBold }
                                CardLine { unit: root.boardUnit; boardLine: true; width: 100 * root.boardUnit; text: root.v?.labels?.colDelta ?? ""; color: Kit.Tokens.muted; size: 12; weight: Font.DemiBold }
                                CardLine { unit: root.boardUnit; boardLine: true; width: 160 * root.boardUnit; text: root.v?.labels?.colActions ?? ""; color: Kit.Tokens.muted; size: 12; weight: Font.DemiBold }
                            }

                            ListView {
                                id: hitsList
                                objectName: "csHitsList"
                                visible: (root.v?.hasSearch ?? false) || (root.v?.hits?.length ?? 0) > 0
                                width: parent.width
                                height: parent.height - 80 * root.boardUnit - ((root.v?.pokeOpen ?? false) ? 56 * root.boardUnit : 0)
                                clip: true
                                spacing: 4 * root.boardUnit
                                model: root.v ? root.v.hits : null
                                delegate: Rectangle {
                                    id: hitRow
                                    required property int index
                                    required property var modelData
                                    objectName: "csHitRow." + hitRow.index
                                    width: ListView.view.width
                                    height: 36 * root.boardUnit
                                    radius: 8 * root.boardUnit
                                    color: hitRow.modelData.selected ? Qt.alpha(Kit.Tokens.accent, 0.18) : Kit.Tokens.surface
                                    border.width: 1 * root.boardUnit
                                    border.color: hitRow.modelData.selected ? Kit.Tokens.accent : ThemeInk.hairline
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: root.searchModel.selectAddress(hitRow.modelData.addrHex, hitRow.modelData.value)
                                    }
                                    Row {
                                        anchors.fill: parent
                                        anchors.leftMargin: 10 * root.boardUnit
                                        anchors.rightMargin: 8 * root.boardUnit
                                        spacing: 8 * root.boardUnit
                                        CardLine { unit: root.boardUnit; boardLine: true; anchors.verticalCenter: parent.verticalCenter; width: 132 * root.boardUnit; text: hitRow.modelData.addrHex; color: Kit.Tokens.accent; size: 13; weight: Font.DemiBold; elide: Text.ElideRight }
                                        CardLine { unit: root.boardUnit; boardLine: true; anchors.verticalCenter: parent.verticalCenter; width: 148 * root.boardUnit; text: hitRow.modelData.value; color: Kit.Tokens.textStrong; size: 13; elide: Text.ElideRight }
                                        CardLine { unit: root.boardUnit; boardLine: true; anchors.verticalCenter: parent.verticalCenter; width: 138 * root.boardUnit; text: hitRow.modelData.prev; color: Kit.Tokens.muted; size: 13; elide: Text.ElideRight }
                                        CardLine { unit: root.boardUnit; boardLine: true; anchors.verticalCenter: parent.verticalCenter; width: 98 * root.boardUnit; text: hitRow.modelData.delta; color: ThemeInk.body; size: 13; elide: Text.ElideRight }
                                        Row {
                                            anchors.verticalCenter: parent.verticalCenter
                                            spacing: 6 * root.boardUnit
                                            Rectangle {
                                                width: 68 * root.boardUnit
                                                height: 26 * root.boardUnit
                                                radius: 6 * root.boardUnit
                                                color: ThemeInk.rowSurface
                                                CardLine { unit: root.boardUnit; boardLine: true; anchors.centerIn: parent; text: root.v?.labels?.pokeAction ?? ""; color: Kit.Tokens.textStrong; size: 12 }
                                                MouseArea {
                                                    anchors.fill: parent
                                                    onClicked: root.searchModel.openPoke(hitRow.modelData.addrHex, hitRow.modelData.value)
                                                }
                                            }
                                            Rectangle {
                                                width: 74 * root.boardUnit
                                                height: 26 * root.boardUnit
                                                radius: 6 * root.boardUnit
                                                color: hitRow.modelData.frozen ? Kit.Tokens.accent : ThemeInk.rowSurface
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.centerIn: parent
                                                    text: hitRow.modelData.frozen ? (root.v?.labels?.unfreezeAction ?? "") : (root.v?.labels?.freezeAction ?? "")
                                                    color: hitRow.modelData.frozen ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                                    size: 12
                                                }
                                                MouseArea {
                                                    anchors.fill: parent
                                                    onClicked: root.searchModel.toggleFreeze(hitRow.modelData.addrHex, hitRow.modelData.value)
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Right Zone: Active Freezes + Save / Writers & Hex / DianaSh CLI
                    Column {
                        objectName: "csRightCol"
                        width: 466 * root.boardUnit
                        height: parent.height
                        spacing: 12 * root.boardUnit

                        // Active Freezes
                        Rectangle {
                            objectName: "csFreezesBox"
                            width: parent.width
                            height: 240 * root.boardUnit
                            radius: 16 * root.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * root.boardUnit
                            border.color: ThemeInk.hairline
                            Column {
                                anchors.fill: parent
                                anchors.margins: 14 * root.boardUnit
                                spacing: 8 * root.boardUnit
                                CardLine {
                                    unit: root.boardUnit
                                    boardLine: true
                                    text: root.v?.labels?.freezesHeader ?? ""
                                    color: Kit.Tokens.muted
                                    size: 12
                                    weight: Font.DemiBold
                                }
                                CardLine {
                                    visible: (root.v?.freezes?.length ?? 0) === 0
                                    width: parent.width
                                    wrapMode: Text.WordWrap
                                    unit: root.boardUnit
                                    boardLine: true
                                    text: root.v?.labels?.noFreezes ?? ""
                                    color: Kit.Tokens.muted
                                    size: 13
                                }
                                ListView {
                                    width: parent.width
                                    height: 176 * root.boardUnit
                                    clip: true
                                    spacing: 4 * root.boardUnit
                                    model: root.v ? root.v.freezes : null
                                    delegate: Rectangle {
                                        id: fRow
                                        required property int index
                                        required property var modelData
                                        objectName: "csFreezeRow." + fRow.index
                                        width: ListView.view.width
                                        height: 36 * root.boardUnit
                                        radius: 8 * root.boardUnit
                                        color: Kit.Tokens.surface
                                        border.width: 1 * root.boardUnit
                                        border.color: ThemeInk.hairline
                                        Row {
                                            anchors.fill: parent
                                            anchors.margins: 6 * root.boardUnit
                                            spacing: 6 * root.boardUnit
                                            CardLine { unit: root.boardUnit; boardLine: true; anchors.verticalCenter: parent.verticalCenter; width: 100 * root.boardUnit; text: fRow.modelData.addrHex; color: Kit.Tokens.accent; size: 13; weight: Font.DemiBold }
                                            CardLine { unit: root.boardUnit; boardLine: true; anchors.verticalCenter: parent.verticalCenter; width: 76 * root.boardUnit; text: fRow.modelData.value; color: Kit.Tokens.textStrong; size: 13; elide: Text.ElideRight }
                                            Rectangle {
                                                width: 30 * root.boardUnit; height: 24 * root.boardUnit; radius: 6 * root.boardUnit; color: ThemeInk.rowSurface
                                                CardLine { unit: root.boardUnit; boardLine: true; anchors.centerIn: parent; text: root.v?.labels?.freezeMinus ?? ""; color: Kit.Tokens.textStrong; size: 13 }
                                                MouseArea { anchors.fill: parent; onClicked: root.searchModel.stepFreezeValue(fRow.modelData.id, -1) }
                                            }
                                            Rectangle {
                                                width: 30 * root.boardUnit; height: 24 * root.boardUnit; radius: 6 * root.boardUnit; color: ThemeInk.rowSurface
                                                CardLine { unit: root.boardUnit; boardLine: true; anchors.centerIn: parent; text: root.v?.labels?.freezePlus ?? ""; color: Kit.Tokens.textStrong; size: 13 }
                                                MouseArea { anchors.fill: parent; onClicked: root.searchModel.stepFreezeValue(fRow.modelData.id, 1) }
                                            }
                                            Rectangle {
                                                width: 78 * root.boardUnit; height: 24 * root.boardUnit; radius: 6 * root.boardUnit; color: Qt.alpha(Kit.Tokens.success, 0.22)
                                                CardLine { unit: root.boardUnit; boardLine: true; anchors.centerIn: parent; text: root.v?.labels?.graduateAction ?? ""; color: Kit.Tokens.textStrong; size: 12 }
                                                MouseArea { anchors.fill: parent; onClicked: root.searchModel.graduateFreeze(fRow.modelData.id, false) }
                                            }
                                            Rectangle {
                                                width: 58 * root.boardUnit; height: 24 * root.boardUnit; radius: 6 * root.boardUnit; color: ThemeInk.errorFill
                                                CardLine { unit: root.boardUnit; boardLine: true; anchors.centerIn: parent; text: root.v?.labels?.unfreezeAction ?? ""; color: Kit.Tokens.error; size: 12 }
                                                MouseArea { anchors.fill: parent; onClicked: root.searchModel.removeFreeze(fRow.modelData.id) }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // Inspector / Save / CLI Tabs
                        Rectangle {
                            width: parent.width
                            height: parent.height - 252 * root.boardUnit
                            radius: 16 * root.boardUnit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * root.boardUnit
                            border.color: ThemeInk.hairline
                            Column {
                                anchors.fill: parent
                                anchors.margins: 14 * root.boardUnit
                                spacing: 10 * root.boardUnit

                                Row {
                                    width: parent.width
                                    height: 32 * root.boardUnit
                                    spacing: 6 * root.boardUnit
                                    Rectangle {
                                        objectName: "csTabSave"
                                        width: (parent.width - 12 * root.boardUnit) / 3
                                        height: parent.height
                                        radius: 8 * root.boardUnit
                                        color: (root.v?.isTabSave ?? true) ? Kit.Tokens.accent : Kit.Tokens.surface
                                        CardLine { unit: root.boardUnit; boardLine: true; anchors.centerIn: parent; text: root.v?.labels?.tabSave ?? ""; color: (root.v?.isTabSave ?? true) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong; size: 13; weight: Font.DemiBold }
                                        MouseArea { anchors.fill: parent; onClicked: root.searchModel.setRightTabIndex(0) }
                                    }
                                    Rectangle {
                                        objectName: "csTabInspect"
                                        width: (parent.width - 12 * root.boardUnit) / 3
                                        height: parent.height
                                        radius: 8 * root.boardUnit
                                        color: (root.v?.isTabInspect ?? false) ? Kit.Tokens.accent : Kit.Tokens.surface
                                        CardLine { unit: root.boardUnit; boardLine: true; anchors.centerIn: parent; text: root.v?.labels?.tabInspect ?? ""; color: (root.v?.isTabInspect ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong; size: 13; weight: Font.DemiBold }
                                        MouseArea { anchors.fill: parent; onClicked: root.searchModel.setRightTabIndex(1) }
                                    }
                                    Rectangle {
                                        objectName: "csTabCli"
                                        width: (parent.width - 12 * root.boardUnit) / 3
                                        height: parent.height
                                        radius: 8 * root.boardUnit
                                        color: (root.v?.isTabCli ?? false) ? Kit.Tokens.accent : Kit.Tokens.surface
                                        CardLine { unit: root.boardUnit; boardLine: true; anchors.centerIn: parent; text: root.v?.labels?.tabCli ?? ""; color: (root.v?.isTabCli ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong; size: 13; weight: Font.DemiBold }
                                        MouseArea { anchors.fill: parent; onClicked: root.searchModel.setRightTabIndex(2) }
                                    }
                                }

                                // Tab 0: Save Cheat
                                Column {
                                    visible: root.v?.isTabSave ?? true
                                    width: parent.width
                                    spacing: 10 * root.boardUnit
                                    CardLine {
                                        visible: root.v?.hasSelected ?? false
                                        unit: root.boardUnit
                                        boardLine: true
                                        text: (root.v?.selectedAddr ?? "") + (root.v?.selectedVal ?? "")
                                        color: Kit.Tokens.accent
                                        size: 14
                                        weight: Font.DemiBold
                                    }
                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.v?.labels?.saveTitleLabel ?? ""; color: Kit.Tokens.muted; size: 12; weight: Font.DemiBold }
                                    TextField {
                                        objectName: "csSaveTitleField"
                                        width: parent.width
                                        height: 36 * root.boardUnit
                                        text: root.v?.saveTitle ?? ""
                                        placeholderText: root.v?.labels?.saveTitlePlaceholder ?? ""
                                        color: Kit.Tokens.textStrong
                                        font.family: Kit.Tokens.faceText
                                        font.pixelSize: 14 * root.boardUnit
                                        background: Rectangle { radius: 8 * root.boardUnit; color: Kit.Tokens.surface; border.width: 1 * root.boardUnit; border.color: ThemeInk.hairline }
                                        onTextEdited: root.searchModel.setSaveTitle(text)
                                    }
                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.v?.labels?.saveNotesLabel ?? ""; color: Kit.Tokens.muted; size: 12; weight: Font.DemiBold }
                                    TextField {
                                        objectName: "csSaveNotesField"
                                        width: parent.width
                                        height: 36 * root.boardUnit
                                        text: root.v?.saveNotes ?? ""
                                        placeholderText: root.v?.labels?.saveNotesPlaceholder ?? ""
                                        color: Kit.Tokens.textStrong
                                        font.family: Kit.Tokens.faceText
                                        font.pixelSize: 14 * root.boardUnit
                                        background: Rectangle { radius: 8 * root.boardUnit; color: Kit.Tokens.surface; border.width: 1 * root.boardUnit; border.color: ThemeInk.hairline }
                                        onTextEdited: root.searchModel.setSaveNotes(text)
                                    }
                                    Rectangle {
                                        width: parent.width
                                        height: 32 * root.boardUnit
                                        radius: 8 * root.boardUnit
                                        color: Kit.Tokens.surface
                                        Row {
                                            anchors.fill: parent
                                            anchors.leftMargin: 10 * root.boardUnit
                                            spacing: 10 * root.boardUnit
                                            Rectangle {
                                                anchors.verticalCenter: parent.verticalCenter
                                                width: 16 * root.boardUnit
                                                height: 16 * root.boardUnit
                                                radius: 4 * root.boardUnit
                                                color: (root.v?.saveEnable ?? true) ? Kit.Tokens.accent : ThemeInk.rowSurface
                                            }
                                            CardLine { unit: root.boardUnit; boardLine: true; anchors.verticalCenter: parent.verticalCenter; text: root.v?.labels?.saveEnableLabel ?? ""; color: Kit.Tokens.textStrong; size: 13 }
                                        }
                                        MouseArea { anchors.fill: parent; onClicked: root.searchModel.toggleSaveEnable() }
                                    }
                                    Rectangle {
                                        objectName: "csSaveSubmitBtn"
                                        width: parent.width
                                        height: 40 * root.boardUnit
                                        radius: 20 * root.boardUnit
                                        opacity: (root.v?.hasSelected ?? false) ? 1.0 : 0.4
                                        color: Kit.Tokens.accent
                                        CardLine { unit: root.boardUnit; boardLine: true; anchors.centerIn: parent; text: root.v?.labels?.saveSubmitBtn ?? ""; color: Kit.Tokens.overAccent; size: 14; weight: Font.DemiBold }
                                        MouseArea { anchors.fill: parent; enabled: root.v?.hasSelected ?? false; onClicked: root.searchModel.saveToYours() }
                                    }
                                }

                                // Tab 1: Writers & Hex
                                Column {
                                    visible: root.v?.isTabInspect ?? false
                                    width: parent.width
                                    height: parent.height - 44 * root.boardUnit
                                    spacing: 8 * root.boardUnit
                                    Row {
                                        width: parent.width
                                        height: 28 * root.boardUnit
                                        spacing: 6 * root.boardUnit
                                        Rectangle {
                                            width: 106 * root.boardUnit; height: parent.height; radius: 7 * root.boardUnit; color: Kit.Tokens.surface
                                            CardLine { unit: root.boardUnit; boardLine: true; anchors.centerIn: parent; text: root.v?.labels?.watchStartBtn ?? ""; color: Kit.Tokens.textStrong; size: 12 }
                                            MouseArea { anchors.fill: parent; onClicked: root.searchModel.startWatch() }
                                        }
                                        Rectangle {
                                            width: 106 * root.boardUnit; height: parent.height; radius: 7 * root.boardUnit; color: Kit.Tokens.surface; opacity: (root.v?.watchActive ?? false) ? 1.0 : 0.4
                                            CardLine { unit: root.boardUnit; boardLine: true; anchors.centerIn: parent; text: root.v?.labels?.watchRefreshBtn ?? ""; color: Kit.Tokens.textStrong; size: 12 }
                                            MouseArea { anchors.fill: parent; enabled: root.v?.watchActive ?? false; onClicked: root.searchModel.refreshWatch() }
                                        }
                                        Rectangle {
                                            width: 96 * root.boardUnit; height: parent.height; radius: 7 * root.boardUnit; color: Kit.Tokens.surface; opacity: (root.v?.watchActive ?? false) ? 1.0 : 0.4
                                            CardLine { unit: root.boardUnit; boardLine: true; anchors.centerIn: parent; text: root.v?.labels?.watchClearBtn ?? ""; color: Kit.Tokens.textStrong; size: 12 }
                                            MouseArea { anchors.fill: parent; enabled: root.v?.watchActive ?? false; onClicked: root.searchModel.clearWatch() }
                                        }
                                        Rectangle {
                                            visible: (root.v?.romSpace ?? "").length > 0
                                            width: 112 * root.boardUnit; height: parent.height; radius: 7 * root.boardUnit; color: Kit.Tokens.surface
                                            CardLine { unit: root.boardUnit; boardLine: true; anchors.centerIn: parent; text: root.v?.labels?.romScanBtn ?? ""; color: Kit.Tokens.textStrong; size: 12 }
                                            MouseArea { anchors.fill: parent; onClicked: root.searchModel.runRomScan() }
                                        }
                                    }
                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.v?.labels?.writersHeader ?? ""; color: Kit.Tokens.muted; size: 12; weight: Font.DemiBold }
                                    CardLine {
                                        visible: (root.v?.writersAdvice ?? "").length > 0
                                        width: parent.width
                                        wrapMode: Text.WordWrap
                                        unit: root.boardUnit
                                        boardLine: true
                                        text: root.v?.writersAdvice ?? ""
                                        color: Kit.Tokens.muted
                                        size: 12
                                    }
                                    ListView {
                                        width: parent.width
                                        height: 110 * root.boardUnit
                                        clip: true
                                        model: root.v ? root.v.writerMatches : null
                                        delegate: CardLine {
                                            required property var modelData
                                            unit: root.boardUnit
                                            boardLine: true
                                            text: modelData.addrHex + modelData.mnemonic + modelData.operands
                                            color: Kit.Tokens.textStrong
                                            size: 12
                                        }
                                    }
                                    CardLine { unit: root.boardUnit; boardLine: true; text: root.v?.labels?.memHeader ?? ""; color: Kit.Tokens.muted; size: 12; weight: Font.DemiBold }
                                    ListView {
                                        width: parent.width
                                        height: 170 * root.boardUnit
                                        clip: true
                                        model: root.v ? root.v.memRows : null
                                        delegate: CardLine {
                                            required property var modelData
                                            unit: root.boardUnit
                                            boardLine: true
                                            text: modelData.addrHex + modelData.hexCols
                                            color: ThemeInk.body
                                            size: 12
                                        }
                                    }
                                }

                                // Tab 2: DianaSh CLI
                                Column {
                                    visible: root.v?.isTabCli ?? false
                                    width: parent.width
                                    height: parent.height - 44 * root.boardUnit
                                    spacing: 8 * root.boardUnit
                                    ListView {
                                        width: parent.width
                                        height: parent.height - 44 * root.boardUnit
                                        clip: true
                                        spacing: 6 * root.boardUnit
                                        model: root.v ? root.v.cliLog : null
                                        delegate: Column {
                                            id: cliRow
                                            required property var modelData
                                            width: ListView.view.width
                                            spacing: 2 * root.boardUnit
                                            CardLine { unit: root.boardUnit; boardLine: true; width: parent.width; wrapMode: Text.WordWrap; text: cliRow.modelData.cmd; color: Kit.Tokens.accent; size: 12; weight: Font.DemiBold }
                                            CardLine { unit: root.boardUnit; boardLine: true; width: parent.width; wrapMode: Text.WordWrap; text: cliRow.modelData.output; color: cliRow.modelData.ok ? ThemeInk.body : Kit.Tokens.error; size: 12 }
                                        }
                                    }
                                    Row {
                                        width: parent.width
                                        height: 36 * root.boardUnit
                                        spacing: 6 * root.boardUnit
                                        TextField {
                                            id: cliInputField
                                            objectName: "csCliField"
                                            width: parent.width - 74 * root.boardUnit
                                            height: parent.height
                                            text: root.v?.cliInput ?? ""
                                            placeholderText: root.v?.labels?.cliPlaceholder ?? ""
                                            color: Kit.Tokens.textStrong
                                            font.family: Kit.Tokens.faceCode
                                            font.pixelSize: 13 * root.boardUnit
                                            background: Rectangle { radius: 8 * root.boardUnit; color: Kit.Tokens.surface; border.width: 1 * root.boardUnit; border.color: ThemeInk.hairline }
                                            onTextEdited: root.searchModel.setCliInput(text)
                                            onAccepted: root.searchModel.runCli(cliInputField.text)
                                        }
                                        Rectangle {
                                            objectName: "csCliRunBtn"
                                            width: 68 * root.boardUnit
                                            height: parent.height
                                            radius: 8 * root.boardUnit
                                            color: Kit.Tokens.accent
                                            CardLine { unit: root.boardUnit; boardLine: true; anchors.centerIn: parent; text: root.v?.labels?.cliRunBtn ?? ""; color: Kit.Tokens.overAccent; size: 13; weight: Font.DemiBold }
                                            MouseArea { anchors.fill: parent; onClicked: root.searchModel.runCli(cliInputField.text) }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                CardLine {
                    unit: root.boardUnit
                    boardLine: true
                    text: root.v?.labels?.hintBar ?? ""
                    color: Kit.Tokens.muted
                    size: 14
                }
            }
        }
}
