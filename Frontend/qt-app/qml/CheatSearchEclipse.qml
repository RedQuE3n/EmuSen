pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// In-game 3-zone Cheat Search workbench powered by DianaSh (Eclipse 2.0).
FocusScope {
    id: root
    objectName: "cheatSearchCanvas"
    required property CheatSearchModel searchModel
    property int padFamily: Kit.Families.Xbox
    readonly property real boardHeight: 1200
    readonly property real boardUnit: Kit.CanvasUnits.designHeight / root.boardHeight
    readonly property var v: root.searchModel.view

    Kit.NormalizedCanvas {
        id: canvas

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
            controller.actionLines: root.v?.actionLines ?? ""
            Connections {
                target: frame.controller
                function onBackDeclined() { root.searchModel.backRequested() }
                function onActionInvoked(key) { root.searchModel.handleAction(key) }
            }

            Item {
                x: -frame.safeX
                y: -frame.safeY
                width: canvas.width
                height: canvas.height

            Rectangle {
                anchors.fill: parent
                color: ThemeInk.scrimDialog
                MouseArea { anchors.fill: parent }
            }

            Rectangle {
                id: stage
                objectName: "cheatSearchStage"
                anchors.centerIn: parent
                width: 1840 * root.boardUnit
                height: 1072 * root.boardUnit
                radius: 24 * root.boardUnit
                color: Kit.Tokens.surface
                border.width: 1 * root.boardUnit
                border.color: ThemeInk.hairline

                Column {
                    id: rootCol
                    anchors.fill: parent
                    anchors.margins: 20 * root.boardUnit
                    spacing: 10 * root.boardUnit

                    // Top bar: title/subtitle, mode tabs, history chain, Reset, Advance +2s, Back, Resume
                    Item {
                        id: topBar
                        width: parent.width
                        height: 54 * root.boardUnit

                        Column {
                            anchors.left: parent.left
                            anchors.verticalCenter: parent.verticalCenter
                            width: 410 * root.boardUnit
                            spacing: 2 * root.boardUnit
                            CardLine {
                                objectName: "csTitle"
                                unit: root.boardUnit
                                boardLine: true
                                text: root.v?.labels?.title ?? ""
                                color: Kit.Tokens.textStrong
                                size: 22
                                weight: Font.Bold
                            }
                            CardLine {
                                objectName: "csSubtitle"
                                unit: root.boardUnit
                                boardLine: true
                                width: parent.width
                                text: root.v?.labels?.subtitle ?? ""
                                color: Kit.Tokens.muted
                                size: 13
                                elide: Text.ElideRight
                            }
                        }

                        Row {
                            x: 420 * root.boardUnit
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 6 * root.boardUnit
                            Kit.Walkable {
                                id: csMode0
                                objectName: "csModeValue"
                                controller: frame.controller
                                focus: true
                                Component.onCompleted: forceActiveFocus()
                                width: 126 * root.boardUnit
                                height: 34 * root.boardUnit
                                onActivated: root.searchModel.setModeKind(0)
                                KeyNavigation.right: csMode1
                                KeyNavigation.down: (root.v?.isModeValue ?? true) ? (opRepeater.count > 1 ? ((opRepeater.itemAt(0)?.enabled ?? false) ? opRepeater.itemAt(0) : opRepeater.itemAt(1)) : csSpacePill) : ((root.v?.isModeAob ?? false) ? csAobInput : csPtrTargetInput)
                                Rectangle {
                                    anchors.fill: parent
                                    radius: 9 * root.boardUnit
                                    color: (root.v?.isModeValue ?? true) ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                                    border.width: (csMode0.activeFocus ? 2 : 1) * root.boardUnit
                                    border.color: csMode0.activeFocus ? Kit.Tokens.textStrong : ThemeInk.hairline
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.v?.labels?.modeValue ?? ""
                                        color: (root.v?.isModeValue ?? true) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                        size: 13
                                        weight: Font.DemiBold
                                    }
                                }
                            }
                            Kit.Walkable {
                                id: csMode1
                                objectName: "csModeAob"
                                controller: frame.controller
                                width: 134 * root.boardUnit
                                height: 34 * root.boardUnit
                                onActivated: root.searchModel.setModeKind(1)
                                KeyNavigation.left: csMode0
                                KeyNavigation.right: csMode2
                                KeyNavigation.down: (root.v?.isModeValue ?? true) ? (opRepeater.count > 1 ? opRepeater.itemAt(1) : csSpacePill) : ((root.v?.isModeAob ?? false) ? csAobInput : csPtrTargetInput)
                                Rectangle {
                                    anchors.fill: parent
                                    radius: 9 * root.boardUnit
                                    color: (root.v?.isModeAob ?? false) ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                                    border.width: (csMode1.activeFocus ? 2 : 1) * root.boardUnit
                                    border.color: csMode1.activeFocus ? Kit.Tokens.textStrong : ThemeInk.hairline
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.v?.labels?.modeAob ?? ""
                                        color: (root.v?.isModeAob ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                        size: 13
                                        weight: Font.DemiBold
                                    }
                                }
                            }
                            Kit.Walkable {
                                id: csMode2
                                objectName: "csModePointer"
                                controller: frame.controller
                                width: 92 * root.boardUnit
                                height: 34 * root.boardUnit
                                onActivated: root.searchModel.setModeKind(2)
                                KeyNavigation.left: csMode1
                                KeyNavigation.right: csResetBtn
                                KeyNavigation.down: (root.v?.isModeValue ?? true) ? (opRepeater.count > 2 ? opRepeater.itemAt(2) : csSpacePill) : ((root.v?.isModeAob ?? false) ? csRomScanBtn : csPtrTargetInput)
                                Rectangle {
                                    anchors.fill: parent
                                    radius: 9 * root.boardUnit
                                    color: (root.v?.isModePointer ?? false) ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                                    border.width: (csMode2.activeFocus ? 2 : 1) * root.boardUnit
                                    border.color: csMode2.activeFocus ? Kit.Tokens.textStrong : ThemeInk.hairline
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.v?.labels?.modePointer ?? ""
                                        color: (root.v?.isModePointer ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                        size: 13
                                        weight: Font.DemiBold
                                    }
                                }
                            }
                        }

                        Row {
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 8 * root.boardUnit
                            Rectangle {
                                objectName: "csHistoryPill"
                                anchors.verticalCenter: parent.verticalCenter
                                height: 32 * root.boardUnit
                                width: Math.min(280 * root.boardUnit, historyChainText.width + 24 * root.boardUnit)
                                radius: 16 * root.boardUnit
                                color: (root.v?.hasSearch ?? false) ? Qt.alpha(Kit.Tokens.accent, 0.16) : Kit.Tokens.inputSurface
                                border.width: 1 * root.boardUnit
                                border.color: (root.v?.hasSearch ?? false) ? Qt.alpha(Kit.Tokens.accent, 0.45) : ThemeInk.hairline
                                CardLine {
                                    id: historyChainText
                                    objectName: "csHistoryChainText"
                                    unit: root.boardUnit
                                    boardLine: true
                                    anchors.centerIn: parent
                                    text: root.v?.historyChain ?? ""
                                    color: (root.v?.hasSearch ?? false) ? Kit.Tokens.accent : Kit.Tokens.muted
                                    family: Kit.Tokens.faceCode
                                    size: 12
                                    weight: Font.Bold
                                }
                            }
                            Kit.Walkable {
                                id: csResetBtn
                                objectName: "csResetBtn"
                                controller: frame.controller
                                width: 82 * root.boardUnit
                                height: 34 * root.boardUnit
                                onActivated: root.searchModel.resetScan()
                                KeyNavigation.left: csMode2
                                KeyNavigation.right: csAdvanceBtn
                                KeyNavigation.down: freezesList.count > 0 ? freezesList : csTabSave
                                Rectangle {
                                    anchors.fill: parent
                                    radius: 17 * root.boardUnit
                                    color: Kit.Tokens.inputSurface
                                    border.width: (csResetBtn.activeFocus ? 2 : 1) * root.boardUnit
                                    border.color: csResetBtn.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.v?.labels?.resetBtn ?? ""
                                        color: Kit.Tokens.textStrong
                                        size: 13
                                        weight: Font.DemiBold
                                    }
                                }
                            }
                            Kit.Walkable {
                                id: csAdvanceBtn
                                objectName: "csAdvanceBtn"
                                controller: frame.controller
                                width: 152 * root.boardUnit
                                height: 34 * root.boardUnit
                                onActivated: root.searchModel.advancePlay()
                                KeyNavigation.left: csResetBtn
                                KeyNavigation.right: csBackBtn
                                KeyNavigation.down: freezesList.count > 0 ? freezesList : csTabSave
                                Rectangle {
                                    anchors.fill: parent
                                    radius: 17 * root.boardUnit
                                    color: Kit.Tokens.inputSurface
                                    border.width: (csAdvanceBtn.activeFocus ? 2 : 1) * root.boardUnit
                                    border.color: csAdvanceBtn.activeFocus ? Kit.Tokens.textStrong : Qt.alpha(Kit.Tokens.success, 0.55)
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.v?.labels?.advanceBtn ?? ""
                                        color: Kit.Tokens.success
                                        size: 13
                                        weight: Font.DemiBold
                                    }
                                }
                            }
                            Kit.Walkable {
                                id: csBackBtn
                                objectName: "csBackBtn"
                                controller: frame.controller
                                width: 78 * root.boardUnit
                                height: 34 * root.boardUnit
                                onActivated: root.searchModel.backRequested()
                                KeyNavigation.left: csAdvanceBtn
                                KeyNavigation.right: csResumeBtn
                                KeyNavigation.down: freezesList.count > 0 ? freezesList : csTabSave
                                Rectangle {
                                    anchors.fill: parent
                                    radius: 17 * root.boardUnit
                                    color: Kit.Tokens.inputSurface
                                    border.width: (csBackBtn.activeFocus ? 2 : 1) * root.boardUnit
                                    border.color: csBackBtn.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.v?.labels?.backBtn ?? ""
                                        color: Kit.Tokens.textStrong
                                        size: 13
                                        weight: Font.DemiBold
                                    }
                                }
                            }
                            Kit.Walkable {
                                id: csResumeBtn
                                objectName: "csResumeBtn"
                                controller: frame.controller
                                width: 196 * root.boardUnit
                                height: 34 * root.boardUnit
                                onActivated: root.searchModel.resumeRequested()
                                KeyNavigation.left: csBackBtn
                                KeyNavigation.down: freezesList.count > 0 ? freezesList : csTabSave
                                Rectangle {
                                    anchors.fill: parent
                                    radius: 17 * root.boardUnit
                                    color: Kit.Tokens.accent
                                    border.width: (csResumeBtn.activeFocus ? 2 : 0) * root.boardUnit
                                    border.color: Kit.Tokens.textStrong
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.v?.labels?.resumeBtn ?? ""
                                        color: Kit.Tokens.overAccent
                                        size: 13
                                        weight: Font.Bold
                                    }
                                }
                            }
                        }
                    }

                    // Status banner when error or notice exists
                    Rectangle {
                        id: bannerBox
                        objectName: "csBanner"
                        visible: (root.v?.errorText ?? "").length > 0 || (root.v?.noticeText ?? "").length > 0
                        width: parent.width
                        height: 40 * root.boardUnit
                        radius: 10 * root.boardUnit
                        color: (root.v?.errorText ?? "").length > 0 ? Qt.alpha(Kit.Tokens.error, 0.16) : Qt.alpha(Kit.Tokens.success, 0.14)
                        border.width: 1 * root.boardUnit
                        border.color: (root.v?.errorText ?? "").length > 0 ? Kit.Tokens.error : Kit.Tokens.success
                        CardLine {
                            id: bannerText
                            objectName: "csBannerText"
                            unit: root.boardUnit
                            boardLine: true
                            anchors.left: parent.left
                            anchors.leftMargin: 14 * root.boardUnit
                            anchors.right: parent.right
                            anchors.rightMargin: 14 * root.boardUnit
                            anchors.verticalCenter: parent.verticalCenter
                            text: (root.v?.errorText ?? "").length > 0 ? (root.v?.errorText ?? "") : (root.v?.noticeText ?? "")
                            color: (root.v?.errorText ?? "").length > 0 ? Kit.Tokens.error : Kit.Tokens.textStrong
                            size: 14
                            weight: Font.DemiBold
                            elide: Text.ElideRight
                        }
                    }

                    // 3-zone workbench
                    Row {
                        id: columnsRow
                        width: parent.width
                        height: rootCol.height - topBar.height - (bannerBox.visible ? bannerBox.height + rootCol.spacing : 0) - hintRow.height - 2 * rootCol.spacing
                        spacing: 16 * root.boardUnit
                        readonly property var navCenterOrRight: hitsList.count > 0 ? hitsList : (romSection.visible && romHitsList.count > 0 ? romHitsList : (csPokeBtn.enabled ? csPokeBtn : (freezesList.count > 0 ? freezesList : csTabSave)))

                        // ZONE 1 (LEFT): Scan controls, keypad, Scan/Undo CTA
                        Rectangle {
                            id: leftPane
                            objectName: "csLeftPane"
                            width: 530 * root.boardUnit
                            height: parent.height
                            radius: 18 * root.boardUnit
                            color: ThemeInk.rowSurface
                            border.width: 1 * root.boardUnit
                            border.color: ThemeInk.hairline

                            Column {
                                anchors.fill: parent
                                anchors.margins: 16 * root.boardUnit
                                spacing: 8 * root.boardUnit

                                // Value mode controls
                                Column {
                                    visible: root.v?.isModeValue ?? true
                                    width: parent.width
                                    spacing: 8 * root.boardUnit

                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        text: root.v?.labels?.opHeader ?? ""
                                        color: Kit.Tokens.muted
                                        size: 14
                                        weight: Font.DemiBold
                                    }

                                    Grid {
                                        id: opGrid
                                        objectName: "csOpGrid"
                                        columns: 3
                                        width: parent.width
                                        columnSpacing: 6 * root.boardUnit
                                        rowSpacing: 6 * root.boardUnit
                                        Repeater {
                                            id: opRepeater
                                            model: 12
                                            Kit.Walkable {
                                                id: opBtn
                                                required property int index
                                                readonly property var rowOp: root.v?.ops?.[opBtn.index] ?? null
                                                objectName: "csOp." + opBtn.index
                                                controller: frame.controller
                                                width: (leftPane.width - 32 * root.boardUnit - 12 * root.boardUnit) / 3
                                                height: 32 * root.boardUnit
                                                enabled: opBtn.rowOp?.enabled ?? true
                                                onActivated: root.searchModel.setOp(opBtn.rowOp?.id ?? "")
                                                Keys.onLeftPressed: (e) => {
                                                    const rowStart = Math.floor(opBtn.index / 3) * 3
                                                    for (let k = opBtn.index - 1; k >= rowStart; k--) {
                                                        const it = opRepeater.itemAt(k)
                                                        if (it && it.enabled) { it.forceActiveFocus(); e.accepted = true; return }
                                                    }
                                                }
                                                Keys.onRightPressed: (e) => {
                                                    const rowEnd = Math.min(11, Math.floor(opBtn.index / 3) * 3 + 2)
                                                    for (let k = opBtn.index + 1; k <= rowEnd; k++) {
                                                        const it = opRepeater.itemAt(k)
                                                        if (it && it.enabled) { it.forceActiveFocus(); e.accepted = true; return }
                                                    }
                                                    columnsRow.navCenterOrRight.forceActiveFocus()
                                                    e.accepted = true
                                                }
                                                Keys.onUpPressed: (e) => {
                                                    for (let k = opBtn.index - 3; k >= 0; k -= 3) {
                                                        const it = opRepeater.itemAt(k)
                                                        if (it && it.enabled) { it.forceActiveFocus(); e.accepted = true; return }
                                                    }
                                                    const col = opBtn.index % 3
                                                    (col === 0 ? csMode0 : (col === 1 ? csMode1 : csMode2)).forceActiveFocus()
                                                    e.accepted = true
                                                }
                                                Keys.onDownPressed: (e) => {
                                                    for (let k = opBtn.index + 3; k < 12; k += 3) {
                                                        const it = opRepeater.itemAt(k)
                                                        if (it && it.enabled) { it.forceActiveFocus(); e.accepted = true; return }
                                                    }
                                                    (opBtn.index % 3 === 2 ? csAllSpacesPill : csSpacePill).forceActiveFocus()
                                                    e.accepted = true
                                                }
                                                Rectangle {
                                                    anchors.fill: parent
                                                    radius: 8 * root.boardUnit
                                                    opacity: opBtn.enabled ? 1.0 : 0.35
                                                    color: (opBtn.rowOp?.active ?? false) ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                                                    border.width: (opBtn.activeFocus ? 2 : 1) * root.boardUnit
                                                    border.color: opBtn.activeFocus ? Kit.Tokens.textStrong : ThemeInk.hairline
                                                    CardLine {
                                                        unit: root.boardUnit
                                                        boardLine: true
                                                        anchors.centerIn: parent
                                                        text: opBtn.rowOp?.label ?? ""
                                                        color: (opBtn.rowOp?.active ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                                        size: 13
                                                        weight: Font.DemiBold
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    Item {
                                        width: parent.width
                                        height: 30 * root.boardUnit
                                        CardLine {
                                            unit: root.boardUnit
                                            boardLine: true
                                            anchors.left: parent.left
                                            anchors.verticalCenter: parent.verticalCenter
                                            text: root.v?.labels?.formatHeader ?? ""
                                            color: Kit.Tokens.muted
                                            size: 12
                                            weight: Font.Bold
                                        }
                                        Kit.Walkable {
                                            id: csAllSpacesPill
                                            objectName: "csAllSpacesPill"
                                            controller: frame.controller
                                            anchors.right: parent.right
                                            width: 128 * root.boardUnit
                                            height: 28 * root.boardUnit
                                            onActivated: root.searchModel.toggleShowAllSpaces()
                                            KeyNavigation.up: opRepeater.count > 11 ? ((opRepeater.itemAt(11)?.enabled ?? false) ? opRepeater.itemAt(11) : opRepeater.itemAt(5)) : csMode2
                                            KeyNavigation.left: csSpacePill
                                            KeyNavigation.right: columnsRow.navCenterOrRight
                                            KeyNavigation.down: csSpacePill
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 8 * root.boardUnit
                                                color: (root.v?.showAllSpaces ?? false) ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                                                border.width: (csAllSpacesPill.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csAllSpacesPill.activeFocus ? Kit.Tokens.textStrong : ThemeInk.hairline
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.centerIn: parent
                                                    text: root.v?.labels?.showAllSpaces ?? ""
                                                    color: (root.v?.showAllSpaces ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                                    size: 12
                                                    weight: Font.DemiBold
                                                }
                                            }
                                        }
                                    }

                                    Kit.Walkable {
                                        id: csSpacePill
                                        objectName: "csSpacePill"
                                        controller: frame.controller
                                        width: parent.width
                                        height: 32 * root.boardUnit
                                        onActivated: root.searchModel.cycleSpace()
                                        KeyNavigation.up: opRepeater.count > 9 ? ((opRepeater.itemAt(9)?.enabled ?? false) ? opRepeater.itemAt(9) : opRepeater.itemAt(3)) : csMode0
                                        KeyNavigation.right: columnsRow.navCenterOrRight
                                        KeyNavigation.down: csWidth0
                                        Rectangle {
                                            anchors.fill: parent
                                            radius: 8 * root.boardUnit
                                            color: Kit.Tokens.inputSurface
                                            border.width: (csSpacePill.activeFocus ? 2 : 1) * root.boardUnit
                                            border.color: csSpacePill.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                            CardLine {
                                                unit: root.boardUnit
                                                boardLine: true
                                                anchors.left: parent.left
                                                anchors.leftMargin: 10 * root.boardUnit
                                                anchors.right: parent.right
                                                anchors.rightMargin: 10 * root.boardUnit
                                                anchors.verticalCenter: parent.verticalCenter
                                                text: root.v?.spaceLabel ?? ""
                                                color: Kit.Tokens.textStrong
                                                size: 14
                                                weight: Font.DemiBold
                                            }
                                        }
                                    }

                                    // Width 8/16/32
                                    Row {
                                        width: parent.width
                                        spacing: 6 * root.boardUnit
                                        Kit.Walkable {
                                            id: csWidth0
                                            objectName: "csWidth1"
                                            controller: frame.controller
                                            width: (parent.width - 12 * root.boardUnit) / 3
                                            height: 36 * root.boardUnit
                                            onActivated: root.searchModel.setWidth(1)
                                            KeyNavigation.up: csSpacePill
                                            KeyNavigation.right: csWidth1
                                            KeyNavigation.down: csSign0
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 8 * root.boardUnit
                                                color: (root.v?.width ?? 2) === 1 ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                                                border.width: (csWidth0.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csWidth0.activeFocus ? Kit.Tokens.textStrong : ThemeInk.hairline
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.centerIn: parent
                                                    text: root.v?.labels?.width8 ?? ""
                                                    color: (root.v?.width ?? 2) === 1 ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                                    size: 14
                                                    weight: Font.DemiBold
                                                }
                                            }
                                        }
                                        Kit.Walkable {
                                            id: csWidth1
                                            objectName: "csWidth2"
                                            controller: frame.controller
                                            width: csWidth0.width
                                            height: csWidth0.height
                                            onActivated: root.searchModel.setWidth(2)
                                            KeyNavigation.up: csSpacePill
                                            KeyNavigation.left: csWidth0
                                            KeyNavigation.right: csWidth2
                                            KeyNavigation.down: csSign1
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 8 * root.boardUnit
                                                color: (root.v?.width ?? 2) === 2 ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                                                border.width: (csWidth1.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csWidth1.activeFocus ? Kit.Tokens.textStrong : ThemeInk.hairline
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.centerIn: parent
                                                    text: root.v?.labels?.width16 ?? ""
                                                    color: (root.v?.width ?? 2) === 2 ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                                    size: 14
                                                    weight: Font.DemiBold
                                                }
                                            }
                                        }
                                        Kit.Walkable {
                                            id: csWidth2
                                            objectName: "csWidth4"
                                            controller: frame.controller
                                            width: csWidth0.width
                                            height: csWidth0.height
                                            onActivated: root.searchModel.setWidth(4)
                                            KeyNavigation.up: csSpacePill
                                            KeyNavigation.left: csWidth1
                                            KeyNavigation.right: columnsRow.navCenterOrRight
                                            KeyNavigation.down: csSign2
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 8 * root.boardUnit
                                                color: (root.v?.width ?? 2) === 4 ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                                                border.width: (csWidth2.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csWidth2.activeFocus ? Kit.Tokens.textStrong : ThemeInk.hairline
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.centerIn: parent
                                                    text: root.v?.labels?.width32 ?? ""
                                                    color: (root.v?.width ?? 2) === 4 ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                                    size: 14
                                                    weight: Font.DemiBold
                                                }
                                            }
                                        }
                                    }

                                    // Sign Unsigned/Signed/Float
                                    Row {
                                        width: parent.width
                                        spacing: 6 * root.boardUnit
                                        Kit.Walkable {
                                            id: csSign0
                                            objectName: "csSignUnsigned"
                                            controller: frame.controller
                                            width: csWidth0.width
                                            height: csWidth0.height
                                            onActivated: root.searchModel.setSignKind(0)
                                            KeyNavigation.up: csWidth0
                                            KeyNavigation.right: csSign1
                                            KeyNavigation.down: csBase0
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 8 * root.boardUnit
                                                color: (root.v?.isSignUnsigned ?? true) ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                                                border.width: (csSign0.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csSign0.activeFocus ? Kit.Tokens.textStrong : ThemeInk.hairline
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.centerIn: parent
                                                    text: root.v?.labels?.signUnsigned ?? ""
                                                    color: (root.v?.isSignUnsigned ?? true) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                                    size: 14
                                                    weight: Font.DemiBold
                                                }
                                            }
                                        }
                                        Kit.Walkable {
                                            id: csSign1
                                            objectName: "csSignSigned"
                                            controller: frame.controller
                                            width: csWidth0.width
                                            height: csWidth0.height
                                            onActivated: root.searchModel.setSignKind(1)
                                            KeyNavigation.up: csWidth1
                                            KeyNavigation.left: csSign0
                                            KeyNavigation.right: csSign2
                                            KeyNavigation.down: csBase1
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 8 * root.boardUnit
                                                color: (root.v?.isSignSigned ?? false) ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                                                border.width: (csSign1.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csSign1.activeFocus ? Kit.Tokens.textStrong : ThemeInk.hairline
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.centerIn: parent
                                                    text: root.v?.labels?.signSigned ?? ""
                                                    color: (root.v?.isSignSigned ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                                    size: 14
                                                    weight: Font.DemiBold
                                                }
                                            }
                                        }
                                        Kit.Walkable {
                                            id: csSign2
                                            objectName: "csSignFloat"
                                            controller: frame.controller
                                            width: csWidth0.width
                                            height: csWidth0.height
                                            onActivated: root.searchModel.setSignKind(2)
                                            KeyNavigation.up: csWidth2
                                            KeyNavigation.left: csSign1
                                            KeyNavigation.right: columnsRow.navCenterOrRight
                                            KeyNavigation.down: csEndianBtn
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 8 * root.boardUnit
                                                color: (root.v?.isSignFloat ?? false) ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                                                border.width: (csSign2.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csSign2.activeFocus ? Kit.Tokens.textStrong : ThemeInk.hairline
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.centerIn: parent
                                                    text: root.v?.labels?.signFloat ?? ""
                                                    color: (root.v?.isSignFloat ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                                    size: 14
                                                    weight: Font.DemiBold
                                                }
                                            }
                                        }
                                    }

                                    // Base / Aligned / Endian
                                    Row {
                                        width: parent.width
                                        spacing: 6 * root.boardUnit
                                        Kit.Walkable {
                                            id: csBase0
                                            objectName: "csBaseDec"
                                            controller: frame.controller
                                            width: 82 * root.boardUnit
                                            height: 36 * root.boardUnit
                                            onActivated: root.searchModel.setBaseKind(0)
                                            KeyNavigation.up: csSign0
                                            KeyNavigation.right: csBase1
                                            KeyNavigation.down: csValMinus.enabled ? csValMinus : ((root.v?.padOpen ?? false) && padRepeater.count > 0 ? padRepeater.itemAt(0) : csScanBtn)
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 8 * root.boardUnit
                                                color: (root.v?.isBaseDec ?? true) ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                                                border.width: (csBase0.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csBase0.activeFocus ? Kit.Tokens.textStrong : ThemeInk.hairline
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.centerIn: parent
                                                    text: root.v?.labels?.baseDec ?? ""
                                                    color: (root.v?.isBaseDec ?? true) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                                    size: 14
                                                    weight: Font.DemiBold
                                                }
                                            }
                                        }
                                        Kit.Walkable {
                                            id: csBase1
                                            objectName: "csBaseHex"
                                            controller: frame.controller
                                            width: 82 * root.boardUnit
                                            height: csBase0.height
                                            onActivated: root.searchModel.setBaseKind(1)
                                            KeyNavigation.up: csSign1
                                            KeyNavigation.left: csBase0
                                            KeyNavigation.right: csAlignBtn
                                            KeyNavigation.down: csValMinus.enabled ? csValMinus : ((root.v?.padOpen ?? false) && padRepeater.count > 0 ? padRepeater.itemAt(0) : csScanBtn)
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 8 * root.boardUnit
                                                color: (root.v?.isBaseHex ?? false) ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                                                border.width: (csBase1.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csBase1.activeFocus ? Kit.Tokens.textStrong : ThemeInk.hairline
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.centerIn: parent
                                                    text: root.v?.labels?.baseHex ?? ""
                                                    color: (root.v?.isBaseHex ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                                    size: 14
                                                    weight: Font.DemiBold
                                                }
                                            }
                                        }
                                        Kit.Walkable {
                                            id: csAlignBtn
                                            objectName: "csAlignBtn"
                                            controller: frame.controller
                                            width: parent.width - 262 * root.boardUnit
                                            height: csBase0.height
                                            onActivated: root.searchModel.toggleAligned()
                                            KeyNavigation.up: csSign1
                                            KeyNavigation.left: csBase1
                                            KeyNavigation.right: csEndianBtn
                                            KeyNavigation.down: csValPlus.enabled ? csValPlus : csKeypadToggle
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 8 * root.boardUnit
                                                color: (root.v?.aligned ?? true) ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                                                border.width: (csAlignBtn.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csAlignBtn.activeFocus ? Kit.Tokens.textStrong : ThemeInk.hairline
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.centerIn: parent
                                                    text: (root.v?.aligned ?? true) ? (root.v?.labels?.alignedOn ?? "") : (root.v?.labels?.alignedOff ?? "")
                                                    color: (root.v?.aligned ?? true) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                                    size: 14
                                                    weight: Font.DemiBold
                                                }
                                            }
                                        }
                                        Kit.Walkable {
                                            id: csEndianBtn
                                            objectName: "csEndianBtn"
                                            controller: frame.controller
                                            width: 80 * root.boardUnit
                                            height: csBase0.height
                                            onActivated: root.searchModel.cycleEndian()
                                            KeyNavigation.up: csSign2
                                            KeyNavigation.left: csAlignBtn
                                            KeyNavigation.right: columnsRow.navCenterOrRight
                                            KeyNavigation.down: csKeypadToggle
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 8 * root.boardUnit
                                                color: Kit.Tokens.inputSurface
                                                border.width: (csEndianBtn.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csEndianBtn.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.centerIn: parent
                                                    text: root.v?.endianLabel ?? ""
                                                    color: Kit.Tokens.textStrong
                                                    size: 14
                                                    weight: Font.DemiBold
                                                }
                                            }
                                        }
                                    }

                                    // Target value row (input + Keypad) and 4-button nudge row (-10, -1, +1, +10)
                                    Row {
                                        width: parent.width
                                        spacing: 6 * root.boardUnit
                                        opacity: (root.v?.lockValue ?? false) ? 0.45 : 1.0
                                        TextField {
                                            id: csValueInput
                                            objectName: "csValueInput"
                                            width: parent.width - 116 * root.boardUnit
                                            height: 38 * root.boardUnit
                                            topPadding: 4 * root.boardUnit
                                            bottomPadding: 4 * root.boardUnit
                                            leftPadding: 10 * root.boardUnit
                                            rightPadding: 10 * root.boardUnit
                                            verticalAlignment: TextInput.AlignVCenter
                                            enabled: !(root.v?.lockValue ?? false)
                                            text: root.v?.valueText ?? ""
                                            placeholderText: root.v?.labels?.valuePlaceholder ?? ""
                                            color: Kit.Tokens.textStrong
                                            placeholderTextColor: Kit.Tokens.muted
                                            font.family: Kit.Tokens.faceCode
                                            font.pixelSize: 15 * root.boardUnit
                                            onTextEdited: root.searchModel.setValueText(text)
                                            Keys.onUpPressed: csBase1.forceActiveFocus()
                                            Keys.onDownPressed: (csValMinus.enabled ? csValMinus : csScanBtn).forceActiveFocus()
                                            background: Rectangle {
                                                radius: 8 * root.boardUnit
                                                color: Kit.Tokens.inputSurface
                                                border.width: (csValueInput.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csValueInput.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                            }
                                        }
                                        Kit.Walkable {
                                            id: csKeypadToggle
                                            objectName: "csKeypadToggle"
                                            controller: frame.controller
                                            width: 110 * root.boardUnit
                                            height: 38 * root.boardUnit
                                            onActivated: root.searchModel.togglePadKind(0)
                                            KeyNavigation.up: csEndianBtn
                                            KeyNavigation.left: csValPlus10.enabled ? csValPlus10 : csEndianBtn
                                            KeyNavigation.right: columnsRow.navCenterOrRight
                                            KeyNavigation.down: (root.v?.padOpen ?? false) && padRepeater.count > 0 ? padRepeater.itemAt(0) : csScanBtn
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 8 * root.boardUnit
                                                color: (root.v?.padOpen ?? false) ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                                                border.width: (csKeypadToggle.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csKeypadToggle.activeFocus ? Kit.Tokens.textStrong : ThemeInk.hairline
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.centerIn: parent
                                                    text: root.v?.labels?.padToggle ?? ""
                                                    color: (root.v?.padOpen ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                                    size: 13
                                                    weight: Font.DemiBold
                                                }
                                            }
                                        }
                                    }

                                    Row {
                                        width: parent.width
                                        spacing: 6 * root.boardUnit
                                        opacity: (root.v?.lockValue ?? false) ? 0.45 : 1.0
                                        Kit.Walkable {
                                            id: csValMinus10
                                            objectName: "csValMinus10"
                                            controller: frame.controller
                                            width: (parent.width - 18 * root.boardUnit) / 4
                                            height: 30 * root.boardUnit
                                            enabled: !(root.v?.lockValue ?? false)
                                            onActivated: root.searchModel.nudgeValue(-10)
                                            KeyNavigation.up: csBase0
                                            KeyNavigation.right: csValMinus
                                            KeyNavigation.down: (root.v?.padOpen ?? false) && padRepeater.count > 0 ? padRepeater.itemAt(0) : csScanBtn
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 7 * root.boardUnit
                                                color: Kit.Tokens.inputSurface
                                                border.width: (csValMinus10.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csValMinus10.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.centerIn: parent
                                                    text: root.v?.labels?.nudgeMinus10 ?? ""
                                                    color: Kit.Tokens.textStrong
                                                    family: Kit.Tokens.faceCode
                                                    size: 12
                                                    weight: Font.DemiBold
                                                }
                                            }
                                        }
                                        Kit.Walkable {
                                            id: csValMinus
                                            objectName: "csValMinus"
                                            controller: frame.controller
                                            width: csValMinus10.width
                                            height: 30 * root.boardUnit
                                            enabled: !(root.v?.lockValue ?? false)
                                            onActivated: root.searchModel.nudgeValue(-1)
                                            KeyNavigation.up: csBase0
                                            KeyNavigation.left: csValMinus10
                                            KeyNavigation.right: csValPlus
                                            KeyNavigation.down: (root.v?.padOpen ?? false) && padRepeater.count > 0 ? padRepeater.itemAt(0) : csScanBtn
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 7 * root.boardUnit
                                                color: Kit.Tokens.inputSurface
                                                border.width: (csValMinus.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csValMinus.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.centerIn: parent
                                                    text: root.v?.labels?.nudgeMinus1 ?? ""
                                                    color: Kit.Tokens.textStrong
                                                    family: Kit.Tokens.faceCode
                                                    size: 12
                                                    weight: Font.DemiBold
                                                }
                                            }
                                        }
                                        Kit.Walkable {
                                            id: csValPlus
                                            objectName: "csValPlus"
                                            controller: frame.controller
                                            width: csValMinus10.width
                                            height: 30 * root.boardUnit
                                            enabled: !(root.v?.lockValue ?? false)
                                            onActivated: root.searchModel.nudgeValue(1)
                                            KeyNavigation.up: csAlignBtn
                                            KeyNavigation.left: csValMinus
                                            KeyNavigation.right: csValPlus10
                                            KeyNavigation.down: (root.v?.padOpen ?? false) && padRepeater.count > 0 ? padRepeater.itemAt(0) : csScanBtn
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 7 * root.boardUnit
                                                color: Kit.Tokens.inputSurface
                                                border.width: (csValPlus.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csValPlus.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.centerIn: parent
                                                    text: root.v?.labels?.nudgePlus1 ?? ""
                                                    color: Kit.Tokens.textStrong
                                                    family: Kit.Tokens.faceCode
                                                    size: 12
                                                    weight: Font.DemiBold
                                                }
                                            }
                                        }
                                        Kit.Walkable {
                                            id: csValPlus10
                                            objectName: "csValPlus10"
                                            controller: frame.controller
                                            width: csValMinus10.width
                                            height: 30 * root.boardUnit
                                            enabled: !(root.v?.lockValue ?? false)
                                            onActivated: root.searchModel.nudgeValue(10)
                                            KeyNavigation.up: csEndianBtn
                                            KeyNavigation.left: csValPlus
                                            KeyNavigation.right: csKeypadToggle
                                            KeyNavigation.down: (root.v?.padOpen ?? false) && padRepeater.count > 0 ? padRepeater.itemAt(0) : csScanBtn
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 7 * root.boardUnit
                                                color: Kit.Tokens.inputSurface
                                                border.width: (csValPlus10.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csValPlus10.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.centerIn: parent
                                                    text: root.v?.labels?.nudgePlus10 ?? ""
                                                    color: Kit.Tokens.textStrong
                                                    family: Kit.Tokens.faceCode
                                                    size: 12
                                                    weight: Font.DemiBold
                                                }
                                            }
                                        }
                                    }

                                    TextField {
                                        id: csHiInput
                                        objectName: "csHiInput"
                                        visible: root.v?.needsHi ?? false
                                        width: parent.width
                                        height: 46 * root.boardUnit
                                        topPadding: 4 * root.boardUnit
                                        bottomPadding: 4 * root.boardUnit
                                        leftPadding: 10 * root.boardUnit
                                        rightPadding: 10 * root.boardUnit
                                        verticalAlignment: TextInput.AlignVCenter
                                        text: root.v?.hiText ?? ""
                                        placeholderText: root.v?.labels?.hiPlaceholder ?? ""
                                        color: Kit.Tokens.textStrong
                                        placeholderTextColor: Kit.Tokens.muted
                                        font.pixelSize: 14 * root.boardUnit
                                        onTextEdited: root.searchModel.setHiText(text)
                                        Keys.onUpPressed: (csValMinus.enabled ? csValMinus : csBase0).forceActiveFocus()
                                        Keys.onDownPressed: csScanBtn.forceActiveFocus()
                                        background: Rectangle {
                                            radius: 8 * root.boardUnit
                                            color: Kit.Tokens.inputSurface
                                            border.width: (csHiInput.activeFocus ? 2 : 1) * root.boardUnit
                                            border.color: csHiInput.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                        }
                                    }
                                }

                                // AoB mode controls
                                Column {
                                    visible: root.v?.isModeAob ?? false
                                    width: parent.width
                                    spacing: 10 * root.boardUnit
                                    TextField {
                                        id: csAobInput
                                        objectName: "csAobInput"
                                        width: parent.width
                                        height: 46 * root.boardUnit
                                        topPadding: 4 * root.boardUnit
                                        bottomPadding: 4 * root.boardUnit
                                        leftPadding: 10 * root.boardUnit
                                        rightPadding: 10 * root.boardUnit
                                        verticalAlignment: TextInput.AlignVCenter
                                        text: root.v?.aobText ?? ""
                                        placeholderText: root.v?.labels?.aobPlaceholder ?? ""
                                        color: Kit.Tokens.textStrong
                                        placeholderTextColor: Kit.Tokens.muted
                                        font.pixelSize: 14 * root.boardUnit
                                        onTextEdited: root.searchModel.setAobText(text)
                                        Keys.onUpPressed: csMode1.forceActiveFocus()
                                        Keys.onDownPressed: csRomScanBtn.forceActiveFocus()
                                        background: Rectangle {
                                            radius: 8 * root.boardUnit
                                            color: Kit.Tokens.inputSurface
                                            border.width: (csAobInput.activeFocus ? 2 : 1) * root.boardUnit
                                            border.color: csAobInput.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                        }
                                    }
                                    Row {
                                        width: parent.width
                                        spacing: 8 * root.boardUnit
                                        Kit.Walkable {
                                            id: csRomScanBtn
                                            objectName: "csRomScanBtn"
                                            controller: frame.controller
                                            width: (parent.width - 8 * root.boardUnit) / 2
                                            height: 42 * root.boardUnit
                                            onActivated: root.searchModel.runRomScan()
                                            KeyNavigation.up: csMode1
                                            KeyNavigation.right: csAobKeypadBtn
                                            KeyNavigation.down: (root.v?.padOpen ?? false) && padRepeater.count > 0 ? padRepeater.itemAt(0) : csScanBtn
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 8 * root.boardUnit
                                                color: Kit.Tokens.inputSurface
                                                border.width: (csRomScanBtn.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csRomScanBtn.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.centerIn: parent
                                                    text: root.v?.labels?.romScanBtn ?? ""
                                                    color: Kit.Tokens.textStrong
                                                    size: 14
                                                    weight: Font.DemiBold
                                                }
                                            }
                                        }
                                        Kit.Walkable {
                                            id: csAobKeypadBtn
                                            objectName: "csAobKeypadBtn"
                                            controller: frame.controller
                                            width: csRomScanBtn.width
                                            height: 42 * root.boardUnit
                                            onActivated: root.searchModel.togglePadKind(2)
                                            KeyNavigation.up: csMode2
                                            KeyNavigation.left: csRomScanBtn
                                            KeyNavigation.right: columnsRow.navCenterOrRight
                                            KeyNavigation.down: (root.v?.padOpen ?? false) && padRepeater.count > 0 ? padRepeater.itemAt(0) : csScanBtn
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 8 * root.boardUnit
                                                color: (root.v?.padOpen ?? false) ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                                                border.width: (csAobKeypadBtn.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csAobKeypadBtn.activeFocus ? Kit.Tokens.textStrong : ThemeInk.hairline
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.centerIn: parent
                                                    text: root.v?.labels?.padToggle ?? ""
                                                    color: (root.v?.padOpen ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                                    size: 14
                                                    weight: Font.DemiBold
                                                }
                                            }
                                        }
                                    }
                                }

                                // Pointer mode controls
                                Column {
                                    visible: root.v?.isModePointer ?? false
                                    width: parent.width
                                    spacing: 10 * root.boardUnit
                                    TextField {
                                        id: csPtrTargetInput
                                        objectName: "csPtrTargetInput"
                                        width: parent.width
                                        height: 46 * root.boardUnit
                                        topPadding: 4 * root.boardUnit
                                        bottomPadding: 4 * root.boardUnit
                                        leftPadding: 10 * root.boardUnit
                                        rightPadding: 10 * root.boardUnit
                                        verticalAlignment: TextInput.AlignVCenter
                                        text: root.v?.ptrTargetText ?? ""
                                        placeholderText: root.v?.labels?.ptrTargetPlaceholder ?? ""
                                        color: Kit.Tokens.textStrong
                                        placeholderTextColor: Kit.Tokens.muted
                                        font.pixelSize: 14 * root.boardUnit
                                        onTextEdited: root.searchModel.setPtrTargetText(text)
                                        Keys.onUpPressed: csMode2.forceActiveFocus()
                                        Keys.onDownPressed: csPtrKeypadBtn.forceActiveFocus()
                                        background: Rectangle {
                                            radius: 8 * root.boardUnit
                                            color: Kit.Tokens.inputSurface
                                            border.width: (csPtrTargetInput.activeFocus ? 2 : 1) * root.boardUnit
                                            border.color: csPtrTargetInput.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                        }
                                    }
                                    Row {
                                        width: parent.width
                                        spacing: 8 * root.boardUnit
                                        TextField {
                                            id: csPtrMaxOffInput
                                            objectName: "csPtrMaxOffInput"
                                            width: parent.width - 160 * root.boardUnit
                                            height: 46 * root.boardUnit
                                            topPadding: 4 * root.boardUnit
                                            bottomPadding: 4 * root.boardUnit
                                            leftPadding: 10 * root.boardUnit
                                            rightPadding: 10 * root.boardUnit
                                            verticalAlignment: TextInput.AlignVCenter
                                            text: root.v?.ptrMaxOffText ?? ""
                                            placeholderText: root.v?.labels?.ptrMaxOffPlaceholder ?? ""
                                            color: Kit.Tokens.textStrong
                                            placeholderTextColor: Kit.Tokens.muted
                                            font.pixelSize: 14 * root.boardUnit
                                            onTextEdited: root.searchModel.setPtrMaxOffText(text)
                                            Keys.onUpPressed: csPtrTargetInput.forceActiveFocus()
                                            Keys.onDownPressed: ((root.v?.padOpen ?? false) && padRepeater.count > 0 ? padRepeater.itemAt(0) : csScanBtn).forceActiveFocus()
                                            background: Rectangle {
                                                radius: 8 * root.boardUnit
                                                color: Kit.Tokens.inputSurface
                                                border.width: (csPtrMaxOffInput.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csPtrMaxOffInput.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                            }
                                        }
                                        Kit.Walkable {
                                            id: csPtrKeypadBtn
                                            objectName: "csPtrKeypadBtn"
                                            controller: frame.controller
                                            width: 152 * root.boardUnit
                                            height: 46 * root.boardUnit
                                            onActivated: root.searchModel.togglePadKind(3)
                                            KeyNavigation.up: csMode2
                                            KeyNavigation.right: columnsRow.navCenterOrRight
                                            KeyNavigation.down: (root.v?.padOpen ?? false) && padRepeater.count > 0 ? padRepeater.itemAt(0) : csScanBtn
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 8 * root.boardUnit
                                                color: (root.v?.padOpen ?? false) ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                                                border.width: (csPtrKeypadBtn.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csPtrKeypadBtn.activeFocus ? Kit.Tokens.textStrong : ThemeInk.hairline
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.centerIn: parent
                                                    text: root.v?.labels?.padToggle ?? ""
                                                    color: (root.v?.padOpen ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                                    size: 14
                                                    weight: Font.DemiBold
                                                }
                                            }
                                        }
                                    }
                                }

                                // On-screen keypad toggled via Y / UiButton::Search or Keypad button
                                Rectangle {
                                    id: padOverlay
                                    objectName: "csKeypadBox"
                                    visible: root.v?.padOpen ?? false
                                    width: parent.width
                                    height: 182 * root.boardUnit
                                    radius: 12 * root.boardUnit
                                    color: Kit.Tokens.surface
                                    border.width: 1 * root.boardUnit
                                    border.color: ThemeInk.hairline
                                    onVisibleChanged: {
                                        if (visible && padRepeater.count > 0) padRepeater.itemAt(0).forceActiveFocus()
                                        else if (!visible && !csMode0.activeFocus && !csMode1.activeFocus && !csMode2.activeFocus) csScanBtn.forceActiveFocus()
                                    }
                                    Grid {
                                        anchors.fill: parent
                                        anchors.margins: 8 * root.boardUnit
                                        columns: 5
                                        columnSpacing: 6 * root.boardUnit
                                        rowSpacing: 6 * root.boardUnit
                                        Repeater {
                                            id: padRepeater
                                            model: root.v?.padKeys?.length ?? 0
                                            Kit.Walkable {
                                                id: pKey
                                                required property int index
                                                readonly property var keyData: root.v?.padKeys?.[pKey.index] ?? null
                                                objectName: "csPadKey." + (pKey.keyData?.key ?? "")
                                                controller: frame.controller
                                                width: (padOverlay.width - 16 * root.boardUnit - 24 * root.boardUnit) / 5
                                                height: 37 * root.boardUnit
                                                enabled: pKey.keyData?.enabled ?? false
                                                onActivated: root.searchModel.pressPadKey(pKey.keyData?.key ?? "")
                                                Keys.onLeftPressed: (e) => {
                                                    const rowStart = Math.floor(pKey.index / 5) * 5
                                                    for (let k = pKey.index - 1; k >= rowStart; k--) {
                                                        const it = padRepeater.itemAt(k)
                                                        if (it && it.enabled) { it.forceActiveFocus(); e.accepted = true; return }
                                                    }
                                                }
                                                Keys.onRightPressed: (e) => {
                                                    const rowEnd = Math.min(padRepeater.count - 1, Math.floor(pKey.index / 5) * 5 + 4)
                                                    for (let k = pKey.index + 1; k <= rowEnd; k++) {
                                                        const it = padRepeater.itemAt(k)
                                                        if (it && it.enabled) { it.forceActiveFocus(); e.accepted = true; return }
                                                    }
                                                    columnsRow.navCenterOrRight.forceActiveFocus()
                                                    e.accepted = true
                                                }
                                                Keys.onUpPressed: (e) => {
                                                    for (let k = pKey.index - 5; k >= 0; k -= 5) {
                                                        const it = padRepeater.itemAt(k)
                                                        if (it && it.enabled) { it.forceActiveFocus(); e.accepted = true; return }
                                                    }
                                                    if (root.v?.isModeAob ?? false) csAobKeypadBtn.forceActiveFocus()
                                                    else if (root.v?.isModePointer ?? false) csPtrKeypadBtn.forceActiveFocus()
                                                    else (csValMinus.enabled ? csValMinus : csKeypadToggle).forceActiveFocus()
                                                    e.accepted = true
                                                }
                                                Keys.onDownPressed: (e) => {
                                                    for (let k = pKey.index + 5; k < padRepeater.count; k += 5) {
                                                        const it = padRepeater.itemAt(k)
                                                        if (it && it.enabled) { it.forceActiveFocus(); e.accepted = true; return }
                                                    }
                                                    csScanBtn.forceActiveFocus()
                                                    e.accepted = true
                                                }
                                                Rectangle {
                                                    anchors.fill: parent
                                                    radius: 6 * root.boardUnit
                                                    opacity: pKey.enabled ? 1.0 : 0.35
                                                    color: Kit.Tokens.inputSurface
                                                    border.width: (pKey.activeFocus ? 2 : 1) * root.boardUnit
                                                    border.color: pKey.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                                    CardLine {
                                                        unit: root.boardUnit
                                                        boardLine: true
                                                        anchors.centerIn: parent
                                                        text: pKey.keyData?.label ?? ""
                                                        color: Kit.Tokens.textStrong
                                                        size: 14
                                                        weight: Font.DemiBold
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }

                                // Scan / Undo primary CTA row
                                Row {
                                    width: parent.width
                                    spacing: 8 * root.boardUnit
                                    Kit.Walkable {
                                        id: csScanBtn
                                        objectName: "csScanBtn"
                                        controller: frame.controller
                                        width: (root.v?.canUndo ?? false) ? (parent.width - 128 * root.boardUnit) : parent.width
                                        height: 46 * root.boardUnit
                                        onActivated: root.searchModel.runScan()
                                        KeyNavigation.up: (root.v?.padOpen ?? false) && padRepeater.count > 0 ? padRepeater.itemAt(0) : ((root.v?.isModeValue ?? true) ? (csValMinus10.enabled ? csValMinus10 : csBase0) : ((root.v?.isModeAob ?? false) ? csRomScanBtn : csPtrKeypadBtn))
                                        KeyNavigation.right: (root.v?.canUndo ?? false) ? csUndoBtn : columnsRow.navCenterOrRight
                                        Rectangle {
                                            anchors.fill: parent
                                            radius: 23 * root.boardUnit
                                            color: Kit.Tokens.accent
                                            border.width: (csScanBtn.activeFocus ? 2 : 0) * root.boardUnit
                                            border.color: Kit.Tokens.textStrong
                                            CardLine {
                                                unit: root.boardUnit
                                                boardLine: true
                                                anchors.centerIn: parent
                                                text: root.v?.labels?.scanCta ?? ""
                                                color: Kit.Tokens.overAccent
                                                size: 14
                                                weight: Font.DemiBold
                                            }
                                        }
                                    }
                                    Kit.Walkable {
                                        id: csUndoBtn
                                        objectName: "csUndoBtn"
                                        controller: frame.controller
                                        visible: root.v?.canUndo ?? false
                                        width: 120 * root.boardUnit
                                        height: 46 * root.boardUnit
                                        onActivated: root.searchModel.undoScan()
                                        KeyNavigation.up: csKeypadToggle
                                        KeyNavigation.left: csScanBtn
                                        KeyNavigation.right: columnsRow.navCenterOrRight
                                        Rectangle {
                                            anchors.fill: parent
                                            radius: 23 * root.boardUnit
                                            color: Kit.Tokens.inputSurface
                                            border.width: (csUndoBtn.activeFocus ? 2 : 1) * root.boardUnit
                                            border.color: csUndoBtn.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                            CardLine {
                                                unit: root.boardUnit
                                                boardLine: true
                                                anchors.centerIn: parent
                                                text: root.v?.labels?.undoBtn ?? ""
                                                color: Kit.Tokens.textStrong
                                                size: 14
                                                weight: Font.DemiBold
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // ZONE 2 (CENTER): Candidates, ROM Hits, Poke/Freeze actions
                        Rectangle {
                            id: centerPane
                            objectName: "csCenterPane"
                            width: 588 * root.boardUnit
                            height: parent.height
                            radius: 18 * root.boardUnit
                            color: ThemeInk.rowSurface
                            border.width: 1 * root.boardUnit
                            border.color: ThemeInk.hairline

                            Column {
                                id: centerCol
                                anchors.fill: parent
                                anchors.margins: 16 * root.boardUnit
                                spacing: 10 * root.boardUnit

                                Item {
                                    id: candHeader
                                    width: parent.width
                                    height: 36 * root.boardUnit
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.left: parent.left
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: root.v?.labels?.candidatesTitle ?? ""
                                        color: Kit.Tokens.textStrong
                                        size: 28
                                        weight: Font.DemiBold
                                    }
                                    Rectangle {
                                        anchors.right: parent.right
                                        anchors.verticalCenter: parent.verticalCenter
                                        height: 34 * root.boardUnit
                                        width: hitsBadgeWords.width + 24 * root.boardUnit
                                        radius: 17 * root.boardUnit
                                        color: Kit.Tokens.inputSurface
                                        border.width: 1 * root.boardUnit
                                        border.color: ThemeInk.hairline
                                        CardLine {
                                            id: hitsBadgeWords
                                            objectName: "csHitsBadge"
                                            unit: root.boardUnit
                                            boardLine: true
                                            anchors.centerIn: parent
                                            text: root.v?.hitsBadge ?? ""
                                            color: Kit.Tokens.muted
                                            size: 14
                                            weight: Font.DemiBold
                                        }
                                    }
                                }

                                // Candidate rows or empty guide
                                Item {
                                    id: hitsWrap
                                    width: parent.width
                                    height: centerCol.height - candHeader.height - (romSection.visible ? romSection.height + centerCol.spacing : 0) - actionBox.height - 2 * centerCol.spacing
                                    Column {
                                        visible: (root.v?.hits?.length ?? 0) === 0
                                        anchors.centerIn: parent
                                        width: parent.width - 32 * root.boardUnit
                                        spacing: 12 * root.boardUnit
                                        CardLine {
                                            unit: root.boardUnit
                                            boardLine: true
                                            width: parent.width
                                            text: root.v?.labels?.guideTitle ?? ""
                                            color: Kit.Tokens.textStrong
                                            size: 28
                                            weight: Font.DemiBold
                                            wrapMode: Text.WordWrap
                                        }
                                        CardLine {
                                            unit: root.boardUnit
                                            boardLine: true
                                            width: parent.width
                                            text: root.v?.labels?.guideStep1 ?? ""
                                            color: ThemeInk.body
                                            size: 14
                                            wrapMode: Text.WordWrap
                                        }
                                        CardLine {
                                            unit: root.boardUnit
                                            boardLine: true
                                            width: parent.width
                                            text: root.v?.labels?.guideStep2 ?? ""
                                            color: ThemeInk.body
                                            size: 14
                                            wrapMode: Text.WordWrap
                                        }
                                        CardLine {
                                            unit: root.boardUnit
                                            boardLine: true
                                            width: parent.width
                                            text: root.v?.labels?.guideStep3 ?? ""
                                            color: ThemeInk.body
                                            size: 14
                                            wrapMode: Text.WordWrap
                                        }
                                    }

                                    ListView {
                                        id: hitsList
                                        objectName: "csHitsList"
                                        visible: (root.v?.hits?.length ?? 0) > 0
                                        width: parent.width
                                        height: Math.max(144 * root.boardUnit, Math.floor((hitsWrap.height + 6 * root.boardUnit) / (54 * root.boardUnit)) * (54 * root.boardUnit) - 6 * root.boardUnit)
                                        clip: true
                                        spacing: 6 * root.boardUnit
                                        keyNavigationEnabled: true
                                        highlightMoveDuration: 0
                                        property bool fadeTop: !hitsList.atYBeginning
                                        property bool fadeBottom: !hitsList.atYEnd
                                        model: root.v?.hits?.length ?? 0
                                        onCountChanged: if (hitsList.count > 0 && hitsList.currentIndex >= hitsList.count) hitsList.currentIndex = hitsList.count - 1
                                        delegate: Kit.Walkable {
                                            id: hitRow
                                            required property int index
                                            readonly property var hitData: root.v?.hits?.[hitRow.index] ?? null
                                            objectName: "csHitRow." + hitRow.index
                                            controller: frame.controller
                                            width: hitsList.width
                                            height: 48 * root.boardUnit
                                            focus: ListView.isCurrentItem
                                            onActivated: root.searchModel.selectHit(hitRow.index)
                                            onActiveFocusChanged: if (activeFocus) {
                                                hitsList.currentIndex = hitRow.index
                                                if ((root.v?.selectedAddr ?? "") !== (hitRow.hitData?.addrHex ?? "")) root.searchModel.selectHit(hitRow.index)
                                            }
                                            Keys.onLeftPressed: csScanBtn.forceActiveFocus()
                                            Keys.onRightPressed: (csPokeBtn.enabled ? csPokeBtn : (freezesList.count > 0 ? freezesList : csTabSave)).forceActiveFocus()
                                            Keys.onUpPressed: (e) => {
                                                if (hitRow.index === 0) { csMode1.forceActiveFocus(); e.accepted = true }
                                                else { e.accepted = false }
                                            }
                                            Keys.onDownPressed: (e) => {
                                                if (hitRow.index === hitsList.count - 1) {
                                                    (romSection.visible && romHitsList.count > 0 ? romHitsList : (csPokeBtn.enabled ? csPokeBtn : csTabSave)).forceActiveFocus()
                                                    e.accepted = true
                                                } else {
                                                    e.accepted = false
                                                }
                                            }
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 10 * root.boardUnit
                                                color: (hitRow.hitData?.addrHex ?? "") === (root.v?.selectedAddr ?? "") ? Qt.alpha(Kit.Tokens.accent, 0.18) : Kit.Tokens.inputSurface
                                                border.width: (hitRow.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: hitRow.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                                Row {
                                                    anchors.fill: parent
                                                    anchors.leftMargin: 12 * root.boardUnit
                                                    anchors.rightMargin: 12 * root.boardUnit
                                                    spacing: 10 * root.boardUnit
                                                    CardLine {
                                                        width: 140 * root.boardUnit
                                                        anchors.verticalCenter: parent.verticalCenter
                                                        unit: root.boardUnit
                                                        boardLine: true
                                                        text: hitRow.hitData?.addrHex ?? ""
                                                        color: Kit.Tokens.accent
                                                        size: 14
                                                        weight: Font.DemiBold
                                                    }
                                                    CardLine {
                                                        width: 130 * root.boardUnit
                                                        anchors.verticalCenter: parent.verticalCenter
                                                        unit: root.boardUnit
                                                        boardLine: true
                                                        text: hitRow.hitData?.value ?? ""
                                                        color: Kit.Tokens.textStrong
                                                        size: 14
                                                        weight: Font.DemiBold
                                                        elide: Text.ElideRight
                                                    }
                                                    CardLine {
                                                        width: 124 * root.boardUnit
                                                        anchors.verticalCenter: parent.verticalCenter
                                                        unit: root.boardUnit
                                                        boardLine: true
                                                        text: hitRow.hitData?.prev ?? ""
                                                        color: Kit.Tokens.muted
                                                        size: 14
                                                        elide: Text.ElideRight
                                                    }
                                                    CardLine {
                                                        width: 98 * root.boardUnit
                                                        anchors.verticalCenter: parent.verticalCenter
                                                        unit: root.boardUnit
                                                        boardLine: true
                                                        text: hitRow.hitData?.delta ?? ""
                                                        color: Kit.Tokens.success
                                                        size: 14
                                                        weight: Font.DemiBold
                                                        elide: Text.ElideRight
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }

                                // ROM AoB hits (rendered when non-empty)
                                Column {
                                    id: romSection
                                    objectName: "csRomHitsBox"
                                    visible: (root.v?.romHits?.length ?? 0) > 0
                                    width: parent.width
                                    height: 184 * root.boardUnit
                                    spacing: 6 * root.boardUnit
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        text: root.v?.labels?.romHitsHeader ?? ""
                                        color: Kit.Tokens.muted
                                        size: 14
                                        weight: Font.DemiBold
                                    }
                                    ListView {
                                        id: romHitsList
                                        objectName: "csRomHitsList"
                                        width: parent.width
                                        height: parent.height - 38 * root.boardUnit
                                        clip: true
                                        spacing: 4 * root.boardUnit
                                        keyNavigationEnabled: true
                                        model: root.v?.romHits?.length ?? 0
                                        delegate: Kit.Walkable {
                                            id: romRow
                                            required property int index
                                            readonly property var romData: root.v?.romHits?.[romRow.index] ?? null
                                            objectName: "csRomHitRow." + romRow.index
                                            controller: frame.controller
                                            width: romHitsList.width
                                            height: 40 * root.boardUnit
                                            focus: ListView.isCurrentItem
                                            onActivated: root.searchModel.selectRomHit(romRow.index)
                                            Keys.onLeftPressed: csRomScanBtn.forceActiveFocus()
                                            Keys.onRightPressed: (freezesList.count > 0 ? freezesList : csTabSave).forceActiveFocus()
                                            Keys.onUpPressed: (e) => {
                                                if (romRow.index === 0) { (hitsList.count > 0 ? hitsList : csMode1).forceActiveFocus(); e.accepted = true }
                                                else { e.accepted = false }
                                            }
                                            Keys.onDownPressed: (e) => {
                                                if (romRow.index === romHitsList.count - 1) {
                                                    (csPokeBtn.enabled ? csPokeBtn : (freezesList.count > 0 ? freezesList : csTabSave)).forceActiveFocus()
                                                    e.accepted = true
                                                } else {
                                                    e.accepted = false
                                                }
                                            }
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 8 * root.boardUnit
                                                color: Kit.Tokens.inputSurface
                                                border.width: (romRow.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: romRow.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.left: parent.left
                                                    anchors.leftMargin: 12 * root.boardUnit
                                                    anchors.right: parent.right
                                                    anchors.rightMargin: 12 * root.boardUnit
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    text: romRow.romData?.romLine ?? ""
                                                    color: Kit.Tokens.textStrong
                                                    size: 14
                                                    elide: Text.ElideRight
                                                }
                                            }
                                        }
                                    }
                                }

                                // Selected address action bar + inline Poke bar
                                Column {
                                    id: actionBox
                                    width: parent.width
                                    spacing: 8 * root.boardUnit
                                    Rectangle {
                                        width: parent.width
                                        height: 50 * root.boardUnit
                                        radius: 12 * root.boardUnit
                                        color: Kit.Tokens.inputSurface
                                        border.width: 1 * root.boardUnit
                                        border.color: ThemeInk.hairline
                                        CardLine {
                                            objectName: "csSelectedBanner"
                                            unit: root.boardUnit
                                            boardLine: true
                                            anchors.left: parent.left
                                            anchors.leftMargin: 12 * root.boardUnit
                                            anchors.right: actionBtns.left
                                            anchors.rightMargin: 10 * root.boardUnit
                                            anchors.verticalCenter: parent.verticalCenter
                                            text: root.v?.selectedBanner ?? ""
                                            color: Kit.Tokens.textStrong
                                            size: 14
                                            weight: Font.DemiBold
                                            elide: Text.ElideRight
                                        }
                                        Row {
                                            id: actionBtns
                                            anchors.right: parent.right
                                            anchors.rightMargin: 6 * root.boardUnit
                                            anchors.verticalCenter: parent.verticalCenter
                                            spacing: 6 * root.boardUnit
                                            Kit.Walkable {
                                                id: csPokeBtn
                                                objectName: "csPokeBtn"
                                                controller: frame.controller
                                                width: 100 * root.boardUnit
                                                height: 36 * root.boardUnit
                                                enabled: root.v?.hasSelected ?? false
                                                onActivated: root.searchModel.openPoke(root.v?.selectedAddr ?? "", root.v?.selectedVal ?? "")
                                                KeyNavigation.up: romSection.visible && romHitsList.count > 0 ? romHitsList : (hitsList.count > 0 ? hitsList : csMode1)
                                                KeyNavigation.left: csScanBtn
                                                KeyNavigation.right: csFreezeToggleBtn.enabled ? csFreezeToggleBtn : (freezesList.count > 0 ? freezesList : csTabSave)
                                                KeyNavigation.down: (root.v?.pokeOpen ?? false) ? csPokeApplyBtn : csPokeBtn
                                                Rectangle {
                                                    anchors.fill: parent
                                                    radius: 8 * root.boardUnit
                                                    opacity: parent.enabled ? 1.0 : 0.4
                                                    color: Kit.Tokens.surface
                                                    border.width: (csPokeBtn.activeFocus ? 2 : 1) * root.boardUnit
                                                    border.color: csPokeBtn.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                                    CardLine {
                                                        unit: root.boardUnit
                                                        boardLine: true
                                                        anchors.centerIn: parent
                                                        text: root.v?.labels?.pokeAction ?? ""
                                                        color: Kit.Tokens.textStrong
                                                        size: 14
                                                        weight: Font.DemiBold
                                                    }
                                                }
                                            }
                                            Kit.Walkable {
                                                id: csFreezeToggleBtn
                                                objectName: "csFreezeToggleBtn"
                                                controller: frame.controller
                                                width: 118 * root.boardUnit
                                                height: 36 * root.boardUnit
                                                enabled: root.v?.hasSelected ?? false
                                                onActivated: root.searchModel.toggleFreeze(root.v?.selectedAddr ?? "", root.v?.selectedVal ?? "")
                                                KeyNavigation.up: romSection.visible && romHitsList.count > 0 ? romHitsList : (hitsList.count > 0 ? hitsList : csMode1)
                                                KeyNavigation.left: csPokeBtn.enabled ? csPokeBtn : (hitsList.count > 0 ? hitsList : csScanBtn)
                                                KeyNavigation.right: freezesList.count > 0 ? freezesList : csTabSave
                                                KeyNavigation.down: (root.v?.pokeOpen ?? false) ? csPokeCancelBtn : csFreezeToggleBtn
                                                Rectangle {
                                                    anchors.fill: parent
                                                    radius: 8 * root.boardUnit
                                                    opacity: parent.enabled ? 1.0 : 0.4
                                                    color: (root.v?.selectedFrozen ?? false) ? Kit.Tokens.accent : Kit.Tokens.surface
                                                    border.width: (csFreezeToggleBtn.activeFocus ? 2 : 1) * root.boardUnit
                                                    border.color: csFreezeToggleBtn.activeFocus ? Kit.Tokens.textStrong : ThemeInk.hairline
                                                    CardLine {
                                                        unit: root.boardUnit
                                                        boardLine: true
                                                        anchors.centerIn: parent
                                                        text: (root.v?.selectedFrozen ?? false) ? (root.v?.labels?.unfreezeAction ?? "") : (root.v?.labels?.freezeAction ?? "")
                                                        color: (root.v?.selectedFrozen ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                                        size: 14
                                                        weight: Font.DemiBold
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    Row {
                                        visible: root.v?.pokeOpen ?? false
                                        width: parent.width
                                        spacing: 8 * root.boardUnit
                                        TextField {
                                            id: csPokeInput
                                            objectName: "csPokeInput"
                                            width: parent.width - 240 * root.boardUnit
                                            height: 46 * root.boardUnit
                                            topPadding: 4 * root.boardUnit
                                            bottomPadding: 4 * root.boardUnit
                                            leftPadding: 10 * root.boardUnit
                                            rightPadding: 10 * root.boardUnit
                                            verticalAlignment: TextInput.AlignVCenter
                                            text: root.v?.pokeText ?? ""
                                            placeholderText: root.v?.labels?.pokePlaceholder ?? ""
                                            color: Kit.Tokens.textStrong
                                            placeholderTextColor: Kit.Tokens.muted
                                            font.pixelSize: 14 * root.boardUnit
                                            onTextEdited: root.searchModel.setPokeText(text)
                                            Keys.onUpPressed: csPokeBtn.forceActiveFocus()
                                            background: Rectangle {
                                                radius: 8 * root.boardUnit
                                                color: Kit.Tokens.inputSurface
                                                border.width: (csPokeInput.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csPokeInput.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                            }
                                        }
                                        Kit.Walkable {
                                            id: csPokeApplyBtn
                                            objectName: "csPokeApplyBtn"
                                            controller: frame.controller
                                            width: 108 * root.boardUnit
                                            height: 46 * root.boardUnit
                                            onActivated: {
                                                root.searchModel.applyPoke()
                                                csPokeBtn.forceActiveFocus()
                                            }
                                            KeyNavigation.up: csPokeBtn
                                            KeyNavigation.right: csPokeCancelBtn
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 8 * root.boardUnit
                                                color: Kit.Tokens.accent
                                                border.width: (csPokeApplyBtn.activeFocus ? 2 : 0) * root.boardUnit
                                                border.color: Kit.Tokens.textStrong
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.centerIn: parent
                                                    text: root.v?.labels?.pokeApply ?? ""
                                                    color: Kit.Tokens.overAccent
                                                    size: 14
                                                    weight: Font.DemiBold
                                                }
                                            }
                                        }
                                        Kit.Walkable {
                                            id: csPokeCancelBtn
                                            objectName: "csPokeCancelBtn"
                                            controller: frame.controller
                                            width: 116 * root.boardUnit
                                            height: 44 * root.boardUnit
                                            onActivated: {
                                                root.searchModel.cancelPoke()
                                                csPokeBtn.forceActiveFocus()
                                            }
                                            KeyNavigation.up: csFreezeToggleBtn
                                            KeyNavigation.left: csPokeApplyBtn
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 8 * root.boardUnit
                                                color: Kit.Tokens.inputSurface
                                                border.width: (csPokeCancelBtn.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csPokeCancelBtn.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.centerIn: parent
                                                    text: root.v?.labels?.pokeCancel ?? ""
                                                    color: Kit.Tokens.textStrong
                                                    size: 14
                                                    weight: Font.DemiBold
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        // ZONE 3 (RIGHT): Active Freezes + Save / Inspect / CLI tabs
                        Rectangle {
                            id: rightPane
                            objectName: "csRightPane"
                            width: columnsRow.width - leftPane.width - centerPane.width - 2 * columnsRow.spacing
                            height: parent.height
                            radius: 18 * root.boardUnit
                            color: ThemeInk.rowSurface
                            border.width: 1 * root.boardUnit
                            border.color: ThemeInk.hairline

                            Column {
                                id: rightCol
                                anchors.fill: parent
                                anchors.margins: 16 * root.boardUnit
                                spacing: 10 * root.boardUnit

                                Item {
                                    id: freezeHeader
                                    width: parent.width
                                    height: 36 * root.boardUnit
                                    CardLine {
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.left: parent.left
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: root.v?.labels?.freezesHeader ?? ""
                                        color: Kit.Tokens.muted
                                        size: 14
                                        weight: Font.DemiBold
                                    }
                                    CardLine {
                                        objectName: "csFrozenBadge"
                                        unit: root.boardUnit
                                        boardLine: true
                                        anchors.right: parent.right
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: root.v?.frozenBadge ?? ""
                                        color: Kit.Tokens.muted
                                        size: 14
                                        weight: Font.DemiBold
                                    }
                                }

                                Item {
                                    id: freezeArea
                                    width: parent.width
                                    height: 210 * root.boardUnit
                                    CardLine {
                                        visible: (root.v?.freezes?.length ?? 0) === 0
                                        anchors.centerIn: parent
                                        width: parent.width - 24 * root.boardUnit
                                        unit: root.boardUnit
                                        boardLine: true
                                        text: root.v?.labels?.noFreezes ?? ""
                                        color: Kit.Tokens.muted
                                        size: 14
                                        wrapMode: Text.WordWrap
                                    }
                                    ListView {
                                        id: freezesList
                                        objectName: "csFreezesList"
                                        property int activeCol: 0
                                        property bool fadeTop: !freezesList.atYBeginning
                                        property bool fadeBottom: !freezesList.atYEnd
                                        visible: (root.v?.freezes?.length ?? 0) > 0
                                        anchors.fill: parent
                                        clip: true
                                        spacing: 6 * root.boardUnit
                                        keyNavigationEnabled: true
                                        highlightMoveDuration: 0
                                        model: root.v?.freezes?.length ?? 0
                                        onCountChanged: {
                                            if (count > 0 && currentIndex >= count) currentIndex = count - 1
                                            if (count === 0 && freezesList.activeFocus) (hitsList.count > 0 ? hitsList : csTabSave).forceActiveFocus()
                                        }
                                        delegate: FocusScope {
                                            id: fRow
                                            required property int index
                                            readonly property var freezeData: root.v?.freezes?.[fRow.index] ?? null
                                            objectName: "csFreezeRow." + fRow.index
                                            width: freezesList.width
                                            height: 48 * root.boardUnit
                                            focus: ListView.isCurrentItem
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 10 * root.boardUnit
                                                color: Kit.Tokens.inputSurface
                                                border.width: 1 * root.boardUnit
                                                border.color: ThemeInk.hairline
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.left: parent.left
                                                    anchors.leftMargin: 10 * root.boardUnit
                                                    anchors.right: fBtns.left
                                                    anchors.rightMargin: 8 * root.boardUnit
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    text: fRow.freezeData?.line ?? ""
                                                    color: Kit.Tokens.textStrong
                                                    size: 14
                                                    weight: Font.DemiBold
                                                    elide: Text.ElideRight
                                                }
                                                Row {
                                                    id: fBtns
                                                    anchors.right: parent.right
                                                    anchors.rightMargin: 6 * root.boardUnit
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    spacing: 6 * root.boardUnit
                                                    Kit.Walkable {
                                                        id: fMinus
                                                        objectName: "csFreezeMinus." + fRow.index
                                                        controller: frame.controller
                                                        focus: freezesList.activeCol === 0
                                                        width: 40 * root.boardUnit
                                                        height: 36 * root.boardUnit
                                                        onActiveFocusChanged: if (activeFocus) {
                                                            freezesList.activeCol = 0
                                                            freezesList.currentIndex = fRow.index
                                                        }
                                                        onActivated: root.searchModel.stepFreezeIndex(fRow.index, -1)
                                                        KeyNavigation.right: fPlus
                                                        Keys.onLeftPressed: (hitsList.count > 0 ? hitsList : (csFreezeToggleBtn.enabled ? csFreezeToggleBtn : csScanBtn)).forceActiveFocus()
                                                        Keys.onUpPressed: (e) => {
                                                            if (fRow.index === 0) { csResetBtn.forceActiveFocus(); e.accepted = true }
                                                            else { e.accepted = false }
                                                        }
                                                        Keys.onDownPressed: (e) => {
                                                            if (fRow.index === freezesList.count - 1) { csTabSave.forceActiveFocus(); e.accepted = true }
                                                            else { e.accepted = false }
                                                        }
                                                        Rectangle {
                                                            anchors.fill: parent
                                                            radius: 6 * root.boardUnit
                                                            color: Kit.Tokens.surface
                                                            border.width: (fMinus.activeFocus ? 2 : 1) * root.boardUnit
                                                            border.color: fMinus.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                                            CardLine {
                                                                unit: root.boardUnit
                                                                boardLine: true
                                                                anchors.centerIn: parent
                                                                text: root.v?.labels?.freezeMinus ?? ""
                                                                color: Kit.Tokens.textStrong
                                                                size: 14
                                                                weight: Font.DemiBold
                                                            }
                                                        }
                                                    }
                                                    Kit.Walkable {
                                                        id: fPlus
                                                        objectName: "csFreezePlus." + fRow.index
                                                        controller: frame.controller
                                                        focus: freezesList.activeCol === 1
                                                        width: 40 * root.boardUnit
                                                        height: 36 * root.boardUnit
                                                        onActiveFocusChanged: if (activeFocus) {
                                                            freezesList.activeCol = 1
                                                            freezesList.currentIndex = fRow.index
                                                        }
                                                        onActivated: root.searchModel.stepFreezeIndex(fRow.index, 1)
                                                        KeyNavigation.left: fMinus
                                                        KeyNavigation.right: fKeep
                                                        Keys.onUpPressed: (e) => {
                                                            if (fRow.index === 0) { csResetBtn.forceActiveFocus(); e.accepted = true }
                                                            else { e.accepted = false }
                                                        }
                                                        Keys.onDownPressed: (e) => {
                                                            if (fRow.index === freezesList.count - 1) { csTabSave.forceActiveFocus(); e.accepted = true }
                                                            else { e.accepted = false }
                                                        }
                                                        Rectangle {
                                                            anchors.fill: parent
                                                            radius: 6 * root.boardUnit
                                                            color: Kit.Tokens.surface
                                                            border.width: (fPlus.activeFocus ? 2 : 1) * root.boardUnit
                                                            border.color: fPlus.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                                            CardLine {
                                                                unit: root.boardUnit
                                                                boardLine: true
                                                                anchors.centerIn: parent
                                                                text: root.v?.labels?.freezePlus ?? ""
                                                                color: Kit.Tokens.textStrong
                                                                size: 14
                                                                weight: Font.DemiBold
                                                            }
                                                        }
                                                    }
                                                    Kit.Walkable {
                                                        id: fKeep
                                                        objectName: "csFreezePromote." + fRow.index
                                                        controller: frame.controller
                                                        focus: freezesList.activeCol === 2
                                                        width: 118 * root.boardUnit
                                                        height: 36 * root.boardUnit
                                                        onActiveFocusChanged: if (activeFocus) {
                                                            freezesList.activeCol = 2
                                                            freezesList.currentIndex = fRow.index
                                                        }
                                                        onActivated: root.searchModel.graduateFreezeIndex(fRow.index, true)
                                                        KeyNavigation.left: fPlus
                                                        KeyNavigation.right: fDel
                                                        Keys.onUpPressed: (e) => {
                                                            if (fRow.index === 0) { csResetBtn.forceActiveFocus(); e.accepted = true }
                                                            else { e.accepted = false }
                                                        }
                                                        Keys.onDownPressed: (e) => {
                                                            if (fRow.index === freezesList.count - 1) { csTabSave.forceActiveFocus(); e.accepted = true }
                                                            else { e.accepted = false }
                                                        }
                                                        Rectangle {
                                                            anchors.fill: parent
                                                            radius: 6 * root.boardUnit
                                                            color: Qt.alpha(Kit.Tokens.accent, 0.2)
                                                            border.width: (fKeep.activeFocus ? 2 : 1) * root.boardUnit
                                                            border.color: fKeep.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                                            CardLine {
                                                                unit: root.boardUnit
                                                                boardLine: true
                                                                anchors.centerIn: parent
                                                                text: root.v?.labels?.graduateAction ?? ""
                                                                color: Kit.Tokens.textStrong
                                                                size: 14
                                                                weight: Font.DemiBold
                                                            }
                                                        }
                                                    }
                                                    Kit.Walkable {
                                                        id: fDel
                                                        objectName: "csFreezeDelete." + fRow.index
                                                        controller: frame.controller
                                                        focus: freezesList.activeCol === 3
                                                        width: 96 * root.boardUnit
                                                        height: 36 * root.boardUnit
                                                        onActiveFocusChanged: if (activeFocus) {
                                                            freezesList.activeCol = 3
                                                            freezesList.currentIndex = fRow.index
                                                        }
                                                        onActivated: root.searchModel.removeFreezeIndex(fRow.index)
                                                        KeyNavigation.left: fKeep
                                                        Keys.onUpPressed: (e) => {
                                                            if (fRow.index === 0) { csBackBtn.forceActiveFocus(); e.accepted = true }
                                                            else { e.accepted = false }
                                                        }
                                                        Keys.onDownPressed: (e) => {
                                                            if (fRow.index === freezesList.count - 1) { csTabSave.forceActiveFocus(); e.accepted = true }
                                                            else { e.accepted = false }
                                                        }
                                                        Rectangle {
                                                            anchors.fill: parent
                                                            radius: 6 * root.boardUnit
                                                            color: Kit.Tokens.surface
                                                            border.width: (fDel.activeFocus ? 2 : 1) * root.boardUnit
                                                            border.color: fDel.activeFocus ? Kit.Tokens.error : ThemeInk.hairline
                                                            CardLine {
                                                                unit: root.boardUnit
                                                                boardLine: true
                                                                anchors.centerIn: parent
                                                                text: root.v?.labels?.unfreezeAction ?? ""
                                                                color: Kit.Tokens.error
                                                                size: 14
                                                                weight: Font.DemiBold
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }

                                // Right tab bar: Save / Inspect / CLI
                                Row {
                                    id: tabBar
                                    width: parent.width
                                    height: 42 * root.boardUnit
                                    spacing: 6 * root.boardUnit
                                    Kit.Walkable {
                                        id: csTabSave
                                        objectName: "csTabSave"
                                        controller: frame.controller
                                        width: (parent.width - 12 * root.boardUnit) / 3
                                        height: 42 * root.boardUnit
                                        onActivated: root.searchModel.setRightTabIndex(0)
                                        KeyNavigation.up: freezesList.count > 0 ? freezesList : csResetBtn
                                        KeyNavigation.left: hitsList.count > 0 ? hitsList : (csFreezeToggleBtn.enabled ? csFreezeToggleBtn : ((root.v?.isModeValue ?? true) ? csScanBtn : ((root.v?.isModeAob ?? false) ? csAobKeypadBtn : csPtrKeypadBtn)))
                                        KeyNavigation.right: csTabInspect
                                        KeyNavigation.down: (root.v?.isTabSave ?? true) ? csSaveEnableBtn : ((root.v?.isTabInspect ?? false) ? csStartWatchBtn : csCliRunBtn)
                                        Rectangle {
                                            anchors.fill: parent
                                            radius: 8 * root.boardUnit
                                            color: (root.v?.isTabSave ?? true) ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                                            border.width: (csTabSave.activeFocus ? 2 : 1) * root.boardUnit
                                            border.color: csTabSave.activeFocus ? Kit.Tokens.textStrong : ThemeInk.hairline
                                            CardLine {
                                                unit: root.boardUnit
                                                boardLine: true
                                                anchors.centerIn: parent
                                                text: root.v?.labels?.tabSave ?? ""
                                                color: (root.v?.isTabSave ?? true) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                                size: 14
                                                weight: Font.DemiBold
                                            }
                                        }
                                    }
                                    Kit.Walkable {
                                        id: csTabInspect
                                        objectName: "csTabInspect"
                                        controller: frame.controller
                                        width: csTabSave.width
                                        height: 42 * root.boardUnit
                                        onActivated: root.searchModel.setRightTabIndex(1)
                                        KeyNavigation.up: freezesList.count > 0 ? freezesList : csBackBtn
                                        KeyNavigation.left: csTabSave
                                        KeyNavigation.right: csTabCli
                                        KeyNavigation.down: (root.v?.isTabSave ?? true) ? csSaveEnableBtn : ((root.v?.isTabInspect ?? false) ? csStartWatchBtn : csCliRunBtn)
                                        Rectangle {
                                            anchors.fill: parent
                                            radius: 8 * root.boardUnit
                                            color: (root.v?.isTabInspect ?? false) ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                                            border.width: (csTabInspect.activeFocus ? 2 : 1) * root.boardUnit
                                            border.color: csTabInspect.activeFocus ? Kit.Tokens.textStrong : ThemeInk.hairline
                                            CardLine {
                                                unit: root.boardUnit
                                                boardLine: true
                                                anchors.centerIn: parent
                                                text: root.v?.labels?.tabInspect ?? ""
                                                color: (root.v?.isTabInspect ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                                size: 14
                                                weight: Font.DemiBold
                                            }
                                        }
                                    }
                                    Kit.Walkable {
                                        id: csTabCli
                                        objectName: "csTabCli"
                                        controller: frame.controller
                                        width: csTabSave.width
                                        height: 42 * root.boardUnit
                                        onActivated: root.searchModel.setRightTabIndex(2)
                                        KeyNavigation.up: freezesList.count > 0 ? freezesList : csResumeBtn
                                        KeyNavigation.left: csTabInspect
                                        KeyNavigation.down: (root.v?.isTabSave ?? true) ? csSaveEnableBtn : ((root.v?.isTabInspect ?? false) ? csStartWatchBtn : csCliRunBtn)
                                        Rectangle {
                                            anchors.fill: parent
                                            radius: 8 * root.boardUnit
                                            color: (root.v?.isTabCli ?? false) ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                                            border.width: (csTabCli.activeFocus ? 2 : 1) * root.boardUnit
                                            border.color: csTabCli.activeFocus ? Kit.Tokens.textStrong : ThemeInk.hairline
                                            CardLine {
                                                unit: root.boardUnit
                                                boardLine: true
                                                anchors.centerIn: parent
                                                text: root.v?.labels?.tabCli ?? ""
                                                color: (root.v?.isTabCli ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                                size: 14
                                                weight: Font.DemiBold
                                            }
                                        }
                                    }
                                }

                                // Tab body
                                Item {
                                    width: parent.width
                                    height: rightCol.height - freezeHeader.height - freezeArea.height - tabBar.height - 3 * rightCol.spacing
                                    clip: true

                                    // Tab 0: Save Cheat (live code preview + title + notes + enable + Save button)
                                    Column {
                                        visible: root.v?.isTabSave ?? true
                                        anchors.fill: parent
                                        spacing: 8 * root.boardUnit
                                        Rectangle {
                                            id: savePreviewCard
                                            objectName: "csSavePreviewCard"
                                            width: parent.width
                                            height: 92 * root.boardUnit
                                            radius: 10 * root.boardUnit
                                            color: Qt.rgba(0, 0, 0, 0.34)
                                            border.width: 1 * root.boardUnit
                                            border.color: ThemeInk.hairline
                                            Column {
                                                anchors.fill: parent
                                                anchors.margins: 10 * root.boardUnit
                                                spacing: 4 * root.boardUnit
                                                Item {
                                                    width: parent.width
                                                    height: 20 * root.boardUnit
                                                    CardLine {
                                                        objectName: "csSavePreviewTarget"
                                                        anchors.left: parent.left
                                                        anchors.verticalCenter: parent.verticalCenter
                                                        unit: root.boardUnit
                                                        boardLine: true
                                                        text: root.v?.savePreviewTarget ?? ""
                                                        color: Kit.Tokens.accent
                                                        family: Kit.Tokens.faceCode
                                                        size: 12
                                                        weight: Font.Bold
                                                    }
                                                    Rectangle {
                                                        anchors.right: parent.right
                                                        anchors.verticalCenter: parent.verticalCenter
                                                        height: 20 * root.boardUnit
                                                        width: codecWords.width + 14 * root.boardUnit
                                                        radius: 10 * root.boardUnit
                                                        color: Qt.alpha(Kit.Tokens.success, 0.18)
                                                        border.width: 1 * root.boardUnit
                                                        border.color: Qt.alpha(Kit.Tokens.success, 0.45)
                                                        CardLine {
                                                            id: codecWords
                                                            objectName: "csSavePreviewCodec"
                                                            anchors.centerIn: parent
                                                            unit: root.boardUnit
                                                            boardLine: true
                                                            text: root.v?.savePreviewCodec ?? ""
                                                            color: Kit.Tokens.success
                                                            family: Kit.Tokens.faceCode
                                                            size: 11
                                                            weight: Font.Bold
                                                        }
                                                    }
                                                }
                                                CardLine {
                                                    objectName: "csSavePreviewCode"
                                                    width: parent.width
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    text: root.v?.savePreviewCode ?? ""
                                                    color: Kit.Tokens.textStrong
                                                    family: Kit.Tokens.faceCode
                                                    size: 13
                                                    weight: Font.Bold
                                                    maximumLineCount: 2
                                                    elide: Text.ElideRight
                                                }
                                                CardLine {
                                                    objectName: "csSavePreviewNote"
                                                    width: parent.width
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    text: root.v?.savePreviewNote ?? ""
                                                    color: Kit.Tokens.muted
                                                    size: 11
                                                    elide: Text.ElideRight
                                                }
                                            }
                                        }
                                        CardLine {
                                            unit: root.boardUnit
                                            boardLine: true
                                            text: root.v?.labels?.saveTitleLabel ?? ""
                                            color: Kit.Tokens.muted
                                            size: 12
                                            weight: Font.DemiBold
                                        }
                                        TextField {
                                            id: csSaveTitleInput
                                            objectName: "csSaveTitleInput"
                                            width: parent.width
                                            height: 36 * root.boardUnit
                                            topPadding: 4 * root.boardUnit
                                            bottomPadding: 4 * root.boardUnit
                                            leftPadding: 10 * root.boardUnit
                                            rightPadding: 10 * root.boardUnit
                                            verticalAlignment: TextInput.AlignVCenter
                                            text: root.v?.saveTitle ?? ""
                                            placeholderText: root.v?.labels?.saveTitlePlaceholder ?? ""
                                            color: Kit.Tokens.textStrong
                                            placeholderTextColor: Kit.Tokens.muted
                                            font.pixelSize: 13 * root.boardUnit
                                            onTextEdited: root.searchModel.setSaveTitle(text)
                                            Keys.onUpPressed: csTabSave.forceActiveFocus()
                                            Keys.onDownPressed: csSaveNotesInput.forceActiveFocus()
                                            background: Rectangle {
                                                radius: 8 * root.boardUnit
                                                color: Kit.Tokens.inputSurface
                                                border.width: (csSaveTitleInput.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csSaveTitleInput.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                            }
                                        }
                                        CardLine {
                                            unit: root.boardUnit
                                            boardLine: true
                                            text: root.v?.labels?.saveNotesLabel ?? ""
                                            color: Kit.Tokens.muted
                                            size: 12
                                            weight: Font.DemiBold
                                        }
                                        TextField {
                                            id: csSaveNotesInput
                                            objectName: "csSaveNotesInput"
                                            width: parent.width
                                            height: 36 * root.boardUnit
                                            topPadding: 4 * root.boardUnit
                                            bottomPadding: 4 * root.boardUnit
                                            leftPadding: 10 * root.boardUnit
                                            rightPadding: 10 * root.boardUnit
                                            verticalAlignment: TextInput.AlignVCenter
                                            text: root.v?.saveNotes ?? ""
                                            placeholderText: root.v?.labels?.saveNotesPlaceholder ?? ""
                                            color: Kit.Tokens.textStrong
                                            placeholderTextColor: Kit.Tokens.muted
                                            font.pixelSize: 13 * root.boardUnit
                                            onTextEdited: root.searchModel.setSaveNotes(text)
                                            Keys.onUpPressed: csSaveTitleInput.forceActiveFocus()
                                            Keys.onDownPressed: csSaveEnableBtn.forceActiveFocus()
                                            background: Rectangle {
                                                radius: 8 * root.boardUnit
                                                color: Kit.Tokens.inputSurface
                                                border.width: (csSaveNotesInput.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csSaveNotesInput.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                            }
                                        }
                                        Kit.Walkable {
                                            id: csSaveEnableBtn
                                            objectName: "csSaveEnableBtn"
                                            controller: frame.controller
                                            width: parent.width
                                            height: 38 * root.boardUnit
                                            onActivated: root.searchModel.toggleSaveEnable()
                                            KeyNavigation.up: csTabSave
                                            KeyNavigation.left: csFreezeToggleBtn.enabled ? csFreezeToggleBtn : (hitsList.count > 0 ? hitsList : csScanBtn)
                                            KeyNavigation.down: csSaveSubmitBtn
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 8 * root.boardUnit
                                                color: Kit.Tokens.inputSurface
                                                border.width: (csSaveEnableBtn.activeFocus ? 2 : 1) * root.boardUnit
                                                border.color: csSaveEnableBtn.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.left: parent.left
                                                    anchors.leftMargin: 12 * root.boardUnit
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    text: root.v?.labels?.saveEnableLabel ?? ""
                                                    color: Kit.Tokens.textStrong
                                                    size: 13
                                                }
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.right: parent.right
                                                    anchors.rightMargin: 12 * root.boardUnit
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    text: (root.v?.saveEnable ?? true) ? (root.v?.labels?.yes ?? "") : (root.v?.labels?.no ?? "")
                                                    color: (root.v?.saveEnable ?? true) ? Kit.Tokens.success : Kit.Tokens.muted
                                                    size: 13
                                                    weight: Font.DemiBold
                                                }
                                            }
                                        }
                                        CardLine {
                                            objectName: "csSavedCheatsBadge"
                                            unit: root.boardUnit
                                            boardLine: true
                                            text: root.v?.savedCheatsBadge ?? ""
                                            color: Kit.Tokens.muted
                                            size: 12
                                        }
                                        Kit.Walkable {
                                            id: csSaveSubmitBtn
                                            objectName: "csSaveSubmitBtn"
                                            controller: frame.controller
                                            width: parent.width
                                            height: 40 * root.boardUnit
                                            onActivated: root.searchModel.saveToYours()
                                            KeyNavigation.up: csSaveEnableBtn
                                            KeyNavigation.left: csFreezeToggleBtn.enabled ? csFreezeToggleBtn : (hitsList.count > 0 ? hitsList : csScanBtn)
                                            Rectangle {
                                                anchors.fill: parent
                                                radius: 20 * root.boardUnit
                                                color: Kit.Tokens.accent
                                                border.width: (csSaveSubmitBtn.activeFocus ? 2 : 0) * root.boardUnit
                                                border.color: Kit.Tokens.textStrong
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    anchors.centerIn: parent
                                                    text: root.v?.labels?.saveSubmitBtn ?? ""
                                                    color: Kit.Tokens.overAccent
                                                    size: 14
                                                    weight: Font.Bold
                                                }
                                            }
                                        }
                                    }

                                    // Tab 1: Watchpoints, Writers & Live Hex
                                    Flickable {
                                        id: inspectScroll
                                        visible: root.v?.isTabInspect ?? false
                                        anchors.fill: parent
                                        clip: true
                                        property bool fadeTop: !inspectScroll.atYBeginning
                                        property bool fadeBottom: !inspectScroll.atYEnd
                                        contentWidth: width
                                        contentHeight: inspectCol.implicitHeight
                                        boundsBehavior: Flickable.StopAtBounds
                                        Column {
                                            id: inspectCol
                                            width: inspectScroll.width
                                            spacing: 8 * root.boardUnit
                                            Row {
                                                width: parent.width
                                                spacing: 6 * root.boardUnit
                                                Kit.Walkable {
                                                    id: csStartWatchBtn
                                                    objectName: "csStartWatchBtn"
                                                    controller: frame.controller
                                                    width: 184 * root.boardUnit
                                                    height: 40 * root.boardUnit
                                                    onActivated: root.searchModel.startWatch()
                                                    KeyNavigation.up: csTabInspect
                                                    KeyNavigation.left: csFreezeToggleBtn.enabled ? csFreezeToggleBtn : (hitsList.count > 0 ? hitsList : csScanBtn)
                                                    KeyNavigation.right: csRefreshWatchBtn
                                                    Rectangle {
                                                        anchors.fill: parent
                                                        radius: 8 * root.boardUnit
                                                        color: (root.v?.watchActive ?? false) ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                                                        border.width: (csStartWatchBtn.activeFocus ? 2 : 1) * root.boardUnit
                                                        border.color: csStartWatchBtn.activeFocus ? Kit.Tokens.textStrong : ThemeInk.hairline
                                                        CardLine {
                                                            unit: root.boardUnit
                                                            boardLine: true
                                                            anchors.centerIn: parent
                                                            text: root.v?.labels?.watchStartBtn ?? ""
                                                            color: (root.v?.watchActive ?? false) ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                                            size: 14
                                                            weight: Font.DemiBold
                                                        }
                                                    }
                                                }
                                                Kit.Walkable {
                                                    id: csRefreshWatchBtn
                                                    objectName: "csRefreshWatchBtn"
                                                    controller: frame.controller
                                                    width: parent.width - 372 * root.boardUnit
                                                    height: 40 * root.boardUnit
                                                    onActivated: root.searchModel.refreshWatch()
                                                    KeyNavigation.up: csTabInspect
                                                    KeyNavigation.left: csStartWatchBtn
                                                    KeyNavigation.right: csClearWatchBtn
                                                    Rectangle {
                                                        anchors.fill: parent
                                                        radius: 8 * root.boardUnit
                                                        color: Kit.Tokens.inputSurface
                                                        border.width: (csRefreshWatchBtn.activeFocus ? 2 : 1) * root.boardUnit
                                                        border.color: csRefreshWatchBtn.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                                        CardLine {
                                                            unit: root.boardUnit
                                                            boardLine: true
                                                            anchors.centerIn: parent
                                                            text: root.v?.labels?.watchRefreshBtn ?? ""
                                                            color: Kit.Tokens.textStrong
                                                            size: 14
                                                            weight: Font.DemiBold
                                                        }
                                                    }
                                                }
                                                Kit.Walkable {
                                                    id: csClearWatchBtn
                                                    objectName: "csClearWatchBtn"
                                                    controller: frame.controller
                                                    width: 176 * root.boardUnit
                                                    height: 40 * root.boardUnit
                                                    onActivated: root.searchModel.clearWatch()
                                                    KeyNavigation.up: csTabInspect
                                                    KeyNavigation.left: csRefreshWatchBtn
                                                    Rectangle {
                                                        anchors.fill: parent
                                                        radius: 8 * root.boardUnit
                                                        color: Kit.Tokens.inputSurface
                                                        border.width: (csClearWatchBtn.activeFocus ? 2 : 1) * root.boardUnit
                                                        border.color: csClearWatchBtn.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                                        CardLine {
                                                            unit: root.boardUnit
                                                            boardLine: true
                                                            anchors.centerIn: parent
                                                            text: root.v?.labels?.watchClearBtn ?? ""
                                                            color: Kit.Tokens.textStrong
                                                            size: 14
                                                            weight: Font.DemiBold
                                                        }
                                                    }
                                                }
                                            }

                                            CardLine {
                                                unit: root.boardUnit
                                                boardLine: true
                                                text: root.v?.labels?.watchHitsHeader ?? ""
                                                color: Kit.Tokens.muted
                                                size: 14
                                                weight: Font.DemiBold
                                            }
                                            CardLine {
                                                visible: (root.v?.watchHits?.length ?? 0) === 0
                                                width: parent.width
                                                unit: root.boardUnit
                                                boardLine: true
                                                text: root.v?.labels?.noWatchHits ?? ""
                                                color: ThemeInk.body
                                                size: 14
                                                wrapMode: Text.WordWrap
                                            }
                                            Column {
                                                id: watchHitsList
                                                objectName: "csWatchHitsList"
                                                visible: (root.v?.watchHits?.length ?? 0) > 0
                                                width: parent.width
                                                spacing: 4 * root.boardUnit
                                                Repeater {
                                                    model: root.v?.watchHits?.length ?? 0
                                                    CardLine {
                                                        required property int index
                                                        unit: root.boardUnit
                                                        boardLine: true
                                                        width: watchHitsList.width
                                                        text: root.v?.watchHits?.[index]?.watchLine ?? ""
                                                        color: Kit.Tokens.accent
                                                        size: 14
                                                        weight: Font.DemiBold
                                                    }
                                                }
                                            }

                                            CardLine {
                                                unit: root.boardUnit
                                                boardLine: true
                                                text: root.v?.labels?.writersHeader ?? ""
                                                color: Kit.Tokens.muted
                                                size: 14
                                                weight: Font.DemiBold
                                            }
                                            CardLine {
                                                visible: !(root.v?.writersSupported ?? true) && (root.v?.writersAdvice ?? "").length > 0
                                                width: parent.width
                                                unit: root.boardUnit
                                                boardLine: true
                                                text: root.v?.writersAdvice ?? ""
                                                color: ThemeInk.attention
                                                size: 14
                                                wrapMode: Text.WordWrap
                                            }
                                            Column {
                                                id: writersList
                                                objectName: "csWritersList"
                                                visible: (root.v?.writerMatches?.length ?? 0) > 0
                                                width: parent.width
                                                spacing: 4 * root.boardUnit
                                                Repeater {
                                                    model: root.v?.writerMatches?.length ?? 0
                                                    CardLine {
                                                        required property int index
                                                        unit: root.boardUnit
                                                        boardLine: true
                                                        width: writersList.width
                                                        text: root.v?.writerMatches?.[index]?.writerLine ?? ""
                                                        color: Kit.Tokens.textStrong
                                                        size: 14
                                                        elide: Text.ElideRight
                                                    }
                                                }
                                            }

                                            CardLine {
                                                unit: root.boardUnit
                                                boardLine: true
                                                text: root.v?.labels?.memHeader ?? ""
                                                color: Kit.Tokens.muted
                                                size: 14
                                                weight: Font.DemiBold
                                            }
                                            Column {
                                                id: memList
                                                objectName: "csMemList"
                                                width: parent.width
                                                spacing: 4 * root.boardUnit
                                                Repeater {
                                                    model: root.v?.memRows?.length ?? 0
                                                    CardLine {
                                                        required property int index
                                                        unit: root.boardUnit
                                                        boardLine: true
                                                        width: memList.width
                                                        text: root.v?.memRows?.[index]?.hexLine ?? ""
                                                        color: ThemeInk.body
                                                        size: 14
                                                        wrapMode: Text.WrapAnywhere
                                                    }
                                                }
                                            }
                                        }
                                    }

                                    // Tab 2: DianaSh CLI
                                    Column {
                                        visible: root.v?.isTabCli ?? false
                                        anchors.fill: parent
                                        spacing: 8 * root.boardUnit
                                        ListView {
                                            id: cliLogList
                                            objectName: "csCliLogList"
                                            width: parent.width
                                            height: parent.height - 54 * root.boardUnit
                                            clip: true
                                            spacing: 6 * root.boardUnit
                                            model: root.v?.cliLog?.length ?? 0
                                            delegate: Column {
                                                id: cliEntry
                                                required property int index
                                                readonly property var logData: root.v?.cliLog?.[cliEntry.index] ?? null
                                                width: cliLogList.width
                                                spacing: 2 * root.boardUnit
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    width: parent.width
                                                    text: cliEntry.logData?.cmd ?? ""
                                                    color: Kit.Tokens.accent
                                                    size: 14
                                                    weight: Font.DemiBold
                                                    elide: Text.ElideRight
                                                }
                                                CardLine {
                                                    unit: root.boardUnit
                                                    boardLine: true
                                                    width: parent.width
                                                    text: cliEntry.logData?.output ?? ""
                                                    color: (cliEntry.logData?.ok ?? true) ? ThemeInk.body : Kit.Tokens.error
                                                    size: 14
                                                    wrapMode: Text.WordWrap
                                                }
                                            }
                                        }
                                        Row {
                                            width: parent.width
                                            spacing: 8 * root.boardUnit
                                            TextField {
                                                id: csCliInput
                                                objectName: "csCliInput"
                                                width: parent.width - 104 * root.boardUnit
                                                height: 46 * root.boardUnit
                                                topPadding: 4 * root.boardUnit
                                                bottomPadding: 4 * root.boardUnit
                                                leftPadding: 10 * root.boardUnit
                                                rightPadding: 10 * root.boardUnit
                                                verticalAlignment: TextInput.AlignVCenter
                                                text: root.v?.cliInput ?? ""
                                                placeholderText: root.v?.labels?.cliPlaceholder ?? ""
                                                color: Kit.Tokens.textStrong
                                                placeholderTextColor: Kit.Tokens.muted
                                                font.pixelSize: 14 * root.boardUnit
                                                onTextEdited: root.searchModel.setCliInput(text)
                                                onAccepted: root.searchModel.runCli(text)
                                                Keys.onUpPressed: csTabCli.forceActiveFocus()
                                                background: Rectangle {
                                                    radius: 8 * root.boardUnit
                                                    color: Kit.Tokens.inputSurface
                                                    border.width: (csCliInput.activeFocus ? 2 : 1) * root.boardUnit
                                                    border.color: csCliInput.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                                                }
                                            }
                                            Kit.Walkable {
                                                id: csCliRunBtn
                                                objectName: "csCliRunBtn"
                                                controller: frame.controller
                                                width: 96 * root.boardUnit
                                                height: 46 * root.boardUnit
                                                onActivated: root.searchModel.runCli(csCliInput.text)
                                                KeyNavigation.up: csTabCli
                                                KeyNavigation.left: csFreezeToggleBtn.enabled ? csFreezeToggleBtn : (hitsList.count > 0 ? hitsList : csScanBtn)
                                                Rectangle {
                                                    anchors.fill: parent
                                                    radius: 8 * root.boardUnit
                                                    color: Kit.Tokens.accent
                                                    border.width: (csCliRunBtn.activeFocus ? 2 : 0) * root.boardUnit
                                                    border.color: Kit.Tokens.textStrong
                                                    CardLine {
                                                        unit: root.boardUnit
                                                        boardLine: true
                                                        anchors.centerIn: parent
                                                        text: root.v?.labels?.cliRunBtn ?? ""
                                                        color: Kit.Tokens.overAccent
                                                        size: 14
                                                        weight: Font.DemiBold
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Bottom shortcut hint bar
                    CardLine {
                        id: hintRow
                        objectName: "csHintBar"
                        unit: root.boardUnit
                        boardLine: true
                        text: root.v?.labels?.hintBar ?? ""
                        color: Kit.Tokens.muted
                        size: 14
                    }
                }
            }
            }
        }
    }
}
