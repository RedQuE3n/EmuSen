pragma ComponentBehavior: Bound
import QtQuick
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

    readonly property alias frameController: frame.controller
    readonly property alias mode0: csMode0
    readonly property alias mode1: csMode1
    readonly property alias mode2: csMode2
    readonly property alias resetBtn: csResetBtn
    readonly property alias backBtn: csBackBtn
    readonly property alias resumeBtn: csResumeBtn
    readonly property alias leftPane: leftPane
    readonly property alias centerPane: centerPane
    readonly property alias rightPane: rightPane
    readonly property var navCenterOrRight: centerPane.hitsList.count > 0 ? centerPane.hitsList : (centerPane.romSection.visible && centerPane.romHitsList.count > 0 ? centerPane.romHitsList : (centerPane.pokeBtn.enabled ? centerPane.pokeBtn : (rightPane.freezesList.count > 0 ? rightPane.freezesList : rightPane.tabSave)))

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

                        // Top bar: title/subtitle, mode tabs, history chain, Reset, Advance +2s, Back, Resume.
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
                                CheatSearchButton {
                                    id: csMode0
                                    objectName: "csModeValue"
                                    controller: frame.controller
                                    boardUnit: root.boardUnit
                                    focus: true
                                    Component.onCompleted: forceActiveFocus()
                                    width: 126 * root.boardUnit
                                    height: 34 * root.boardUnit
                                    boxRadius: 9 * root.boardUnit
                                    active: root.v?.isModeValue ?? true
                                    toggleTone: true
                                    text: root.v?.labels?.modeValue ?? ""
                                    textSize: 13
                                    onActivated: root.searchModel.setModeKind(0)
                                    KeyNavigation.right: csMode1
                                    KeyNavigation.down: (root.v?.isModeValue ?? true) ? (leftPane.opRepeater.count > 1 ? ((leftPane.opRepeater.itemAt(0)?.enabled ?? false) ? leftPane.opRepeater.itemAt(0) : leftPane.opRepeater.itemAt(1)) : leftPane.spacePill) : ((root.v?.isModeAob ?? false) ? leftPane.aobInput : leftPane.ptrTargetInput)
                                }
                                CheatSearchButton {
                                    id: csMode1
                                    objectName: "csModeAob"
                                    controller: frame.controller
                                    boardUnit: root.boardUnit
                                    width: 134 * root.boardUnit
                                    height: 34 * root.boardUnit
                                    boxRadius: 9 * root.boardUnit
                                    active: root.v?.isModeAob ?? false
                                    toggleTone: true
                                    text: root.v?.labels?.modeAob ?? ""
                                    textSize: 13
                                    onActivated: root.searchModel.setModeKind(1)
                                    KeyNavigation.left: csMode0
                                    KeyNavigation.right: csMode2
                                    KeyNavigation.down: (root.v?.isModeValue ?? true) ? (leftPane.opRepeater.count > 1 ? leftPane.opRepeater.itemAt(1) : leftPane.spacePill) : ((root.v?.isModeAob ?? false) ? leftPane.aobInput : leftPane.ptrTargetInput)
                                }
                                CheatSearchButton {
                                    id: csMode2
                                    objectName: "csModePointer"
                                    controller: frame.controller
                                    boardUnit: root.boardUnit
                                    width: 92 * root.boardUnit
                                    height: 34 * root.boardUnit
                                    boxRadius: 9 * root.boardUnit
                                    active: root.v?.isModePointer ?? false
                                    toggleTone: true
                                    text: root.v?.labels?.modePointer ?? ""
                                    textSize: 13
                                    onActivated: root.searchModel.setModeKind(2)
                                    KeyNavigation.left: csMode1
                                    KeyNavigation.right: csResetBtn
                                    KeyNavigation.down: (root.v?.isModeValue ?? true) ? (leftPane.opRepeater.count > 2 ? leftPane.opRepeater.itemAt(2) : leftPane.spacePill) : ((root.v?.isModeAob ?? false) ? leftPane.romScanBtn : leftPane.ptrTargetInput)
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
                                CheatSearchButton {
                                    id: csResetBtn
                                    objectName: "csResetBtn"
                                    controller: frame.controller
                                    boardUnit: root.boardUnit
                                    width: 82 * root.boardUnit
                                    height: 34 * root.boardUnit
                                    boxRadius: 17 * root.boardUnit
                                    text: root.v?.labels?.resetBtn ?? ""
                                    textSize: 13
                                    onActivated: root.searchModel.resetScan()
                                    KeyNavigation.left: csMode2
                                    KeyNavigation.right: csAdvanceBtn
                                    KeyNavigation.down: rightPane.freezesList.count > 0 ? rightPane.freezesList : rightPane.tabSave
                                }
                                CheatSearchButton {
                                    id: csAdvanceBtn
                                    objectName: "csAdvanceBtn"
                                    controller: frame.controller
                                    boardUnit: root.boardUnit
                                    width: 152 * root.boardUnit
                                    height: 34 * root.boardUnit
                                    boxRadius: 17 * root.boardUnit
                                    toggleTone: true
                                    idleBorderColor: Qt.alpha(Kit.Tokens.success, 0.55)
                                    textColor: Kit.Tokens.success
                                    text: root.v?.labels?.advanceBtn ?? ""
                                    textSize: 13
                                    onActivated: root.searchModel.advancePlay()
                                    KeyNavigation.left: csResetBtn
                                    KeyNavigation.right: csBackBtn
                                    KeyNavigation.down: rightPane.freezesList.count > 0 ? rightPane.freezesList : rightPane.tabSave
                                }
                                CheatSearchButton {
                                    id: csBackBtn
                                    objectName: "csBackBtn"
                                    controller: frame.controller
                                    boardUnit: root.boardUnit
                                    width: 78 * root.boardUnit
                                    height: 34 * root.boardUnit
                                    boxRadius: 17 * root.boardUnit
                                    text: root.v?.labels?.backBtn ?? ""
                                    textSize: 13
                                    onActivated: root.searchModel.backRequested()
                                    KeyNavigation.left: csAdvanceBtn
                                    KeyNavigation.right: csResumeBtn
                                    KeyNavigation.down: rightPane.freezesList.count > 0 ? rightPane.freezesList : rightPane.tabSave
                                }
                                CheatSearchButton {
                                    id: csResumeBtn
                                    objectName: "csResumeBtn"
                                    controller: frame.controller
                                    boardUnit: root.boardUnit
                                    width: 196 * root.boardUnit
                                    height: 34 * root.boardUnit
                                    boxRadius: 17 * root.boardUnit
                                    primary: true
                                    text: root.v?.labels?.resumeBtn ?? ""
                                    textSize: 13
                                    onActivated: root.searchModel.resumeRequested()
                                    KeyNavigation.left: csBackBtn
                                    KeyNavigation.down: rightPane.freezesList.count > 0 ? rightPane.freezesList : rightPane.tabSave
                                }
                            }
                        }

                        // Status banner when error or notice exists.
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

                        // 3-zone workbench.
                        Row {
                            id: columnsRow
                            width: parent.width
                            height: rootCol.height - topBar.height - (bannerBox.visible ? bannerBox.height + rootCol.spacing : 0) - hintRow.height - 2 * rootCol.spacing
                            spacing: 16 * root.boardUnit

                            CheatSearchLeftPane {
                                id: leftPane
                                host: root
                            }

                            CheatSearchCenterPane {
                                id: centerPane
                                host: root
                            }

                            CheatSearchRightPane {
                                id: rightPane
                                host: root
                                width: columnsRow.width - leftPane.width - centerPane.width - 2 * columnsRow.spacing
                            }
                        }

                        // Bottom shortcut hint bar.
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
