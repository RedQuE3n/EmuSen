pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.App

// Right Cheat Search workbench pane: active freezes list and Save / Inspect / CLI tabs.
Rectangle {
    id: rightPane
    objectName: "csRightPane"
    required property var host

    readonly property alias freezesList: freezesList
    readonly property alias tabSave: csTabSave
    readonly property alias tabInspect: csTabInspect
    readonly property alias tabCli: csTabCli

    height: parent.height
    radius: 18 * rightPane.host.boardUnit
    color: ThemeInk.rowSurface
    border.width: 1 * rightPane.host.boardUnit
    border.color: ThemeInk.hairline

    Column {
        id: rightCol
        anchors.fill: parent
        anchors.margins: 16 * rightPane.host.boardUnit
        spacing: 10 * rightPane.host.boardUnit

        Item {
            id: freezeHeader
            width: parent.width
            height: 36 * rightPane.host.boardUnit
            CardLine {
                unit: rightPane.host.boardUnit
                boardLine: true
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                text: rightPane.host.v?.labels?.freezesHeader ?? ""
                color: Kit.Tokens.muted
                size: 14
                weight: Font.DemiBold
            }
            CardLine {
                objectName: "csFrozenBadge"
                unit: rightPane.host.boardUnit
                boardLine: true
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                text: rightPane.host.v?.frozenBadge ?? ""
                color: Kit.Tokens.muted
                size: 14
                weight: Font.DemiBold
            }
        }

        Item {
            id: freezeArea
            width: parent.width
            height: 210 * rightPane.host.boardUnit
            CardLine {
                visible: (rightPane.host.v?.freezes?.length ?? 0) === 0
                anchors.centerIn: parent
                width: parent.width - 24 * rightPane.host.boardUnit
                unit: rightPane.host.boardUnit
                boardLine: true
                text: rightPane.host.v?.labels?.noFreezes ?? ""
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
                visible: (rightPane.host.v?.freezes?.length ?? 0) > 0
                anchors.fill: parent
                clip: true
                spacing: 6 * rightPane.host.boardUnit
                keyNavigationEnabled: true
                highlightMoveDuration: 0
                model: rightPane.host.v?.freezes?.length ?? 0
                onCountChanged: {
                    if (count > 0 && currentIndex >= count) currentIndex = count - 1
                    if (count === 0 && freezesList.activeFocus) (rightPane.host.centerPane.hitsList.count > 0 ? rightPane.host.centerPane.hitsList : csTabSave).forceActiveFocus()
                }
                delegate: FocusScope {
                    id: fRow
                    required property int index
                    readonly property var freezeData: rightPane.host.v?.freezes?.[fRow.index] ?? null
                    objectName: "csFreezeRow." + fRow.index
                    width: freezesList.width
                    height: 48 * rightPane.host.boardUnit
                    focus: ListView.isCurrentItem
                    Rectangle {
                        anchors.fill: parent
                        radius: 10 * rightPane.host.boardUnit
                        color: Kit.Tokens.inputSurface
                        border.width: 1 * rightPane.host.boardUnit
                        border.color: ThemeInk.hairline
                        CardLine {
                            unit: rightPane.host.boardUnit
                            boardLine: true
                            anchors.left: parent.left
                            anchors.leftMargin: 10 * rightPane.host.boardUnit
                            anchors.right: fBtns.left
                            anchors.rightMargin: 8 * rightPane.host.boardUnit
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
                            anchors.rightMargin: 6 * rightPane.host.boardUnit
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 6 * rightPane.host.boardUnit
                            CheatSearchButton {
                                id: fMinus
                                objectName: "csFreezeMinus." + fRow.index
                                controller: rightPane.host.frameController
                                boardUnit: rightPane.host.boardUnit
                                focus: freezesList.activeCol === 0
                                width: 40 * rightPane.host.boardUnit
                                height: 36 * rightPane.host.boardUnit
                                boxRadius: 6 * rightPane.host.boardUnit
                                fillColor: Kit.Tokens.surface
                                text: rightPane.host.v?.labels?.freezeMinus ?? ""
                                onActiveFocusChanged: if (activeFocus) {
                                    freezesList.activeCol = 0
                                    freezesList.currentIndex = fRow.index
                                }
                                onActivated: rightPane.host.searchModel.stepFreezeIndex(fRow.index, -1)
                                KeyNavigation.right: fPlus
                                Keys.onLeftPressed: (rightPane.host.centerPane.hitsList.count > 0 ? rightPane.host.centerPane.hitsList : (rightPane.host.centerPane.freezeToggleBtn.enabled ? rightPane.host.centerPane.freezeToggleBtn : rightPane.host.leftPane.scanBtn)).forceActiveFocus()
                                Keys.onUpPressed: (e) => {
                                    if (fRow.index === 0) { rightPane.host.resetBtn.forceActiveFocus(); e.accepted = true }
                                    else { e.accepted = false }
                                }
                                Keys.onDownPressed: (e) => {
                                    if (fRow.index === freezesList.count - 1) { csTabSave.forceActiveFocus(); e.accepted = true }
                                    else { e.accepted = false }
                                }
                            }
                            CheatSearchButton {
                                id: fPlus
                                objectName: "csFreezePlus." + fRow.index
                                controller: rightPane.host.frameController
                                boardUnit: rightPane.host.boardUnit
                                focus: freezesList.activeCol === 1
                                width: 40 * rightPane.host.boardUnit
                                height: 36 * rightPane.host.boardUnit
                                boxRadius: 6 * rightPane.host.boardUnit
                                fillColor: Kit.Tokens.surface
                                text: rightPane.host.v?.labels?.freezePlus ?? ""
                                onActiveFocusChanged: if (activeFocus) {
                                    freezesList.activeCol = 1
                                    freezesList.currentIndex = fRow.index
                                }
                                onActivated: rightPane.host.searchModel.stepFreezeIndex(fRow.index, 1)
                                KeyNavigation.left: fMinus
                                KeyNavigation.right: fKeep
                                Keys.onUpPressed: (e) => {
                                    if (fRow.index === 0) { rightPane.host.resetBtn.forceActiveFocus(); e.accepted = true }
                                    else { e.accepted = false }
                                }
                                Keys.onDownPressed: (e) => {
                                    if (fRow.index === freezesList.count - 1) { csTabSave.forceActiveFocus(); e.accepted = true }
                                    else { e.accepted = false }
                                }
                            }
                            CheatSearchButton {
                                id: fKeep
                                objectName: "csFreezePromote." + fRow.index
                                controller: rightPane.host.frameController
                                boardUnit: rightPane.host.boardUnit
                                focus: freezesList.activeCol === 2
                                width: 118 * rightPane.host.boardUnit
                                height: 36 * rightPane.host.boardUnit
                                boxRadius: 6 * rightPane.host.boardUnit
                                fillColor: Qt.alpha(Kit.Tokens.accent, 0.2)
                                text: rightPane.host.v?.labels?.graduateAction ?? ""
                                onActiveFocusChanged: if (activeFocus) {
                                    freezesList.activeCol = 2
                                    freezesList.currentIndex = fRow.index
                                }
                                onActivated: rightPane.host.searchModel.graduateFreezeIndex(fRow.index, true)
                                KeyNavigation.left: fPlus
                                KeyNavigation.right: fDel
                                Keys.onUpPressed: (e) => {
                                    if (fRow.index === 0) { rightPane.host.resetBtn.forceActiveFocus(); e.accepted = true }
                                    else { e.accepted = false }
                                }
                                Keys.onDownPressed: (e) => {
                                    if (fRow.index === freezesList.count - 1) { csTabSave.forceActiveFocus(); e.accepted = true }
                                    else { e.accepted = false }
                                }
                            }
                            CheatSearchButton {
                                id: fDel
                                objectName: "csFreezeDelete." + fRow.index
                                controller: rightPane.host.frameController
                                boardUnit: rightPane.host.boardUnit
                                focus: freezesList.activeCol === 3
                                width: 96 * rightPane.host.boardUnit
                                height: 36 * rightPane.host.boardUnit
                                boxRadius: 6 * rightPane.host.boardUnit
                                fillColor: Kit.Tokens.surface
                                focusBorderColor: Kit.Tokens.error
                                textColor: Kit.Tokens.error
                                text: rightPane.host.v?.labels?.unfreezeAction ?? ""
                                onActiveFocusChanged: if (activeFocus) {
                                    freezesList.activeCol = 3
                                    freezesList.currentIndex = fRow.index
                                }
                                onActivated: rightPane.host.searchModel.removeFreezeIndex(fRow.index)
                                KeyNavigation.left: fKeep
                                Keys.onUpPressed: (e) => {
                                    if (fRow.index === 0) { rightPane.host.backBtn.forceActiveFocus(); e.accepted = true }
                                    else { e.accepted = false }
                                }
                                Keys.onDownPressed: (e) => {
                                    if (fRow.index === freezesList.count - 1) { csTabSave.forceActiveFocus(); e.accepted = true }
                                    else { e.accepted = false }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Right tab bar: Save / Inspect / CLI.
        Row {
            id: tabBar
            width: parent.width
            height: 42 * rightPane.host.boardUnit
            spacing: 6 * rightPane.host.boardUnit
            CheatSearchButton {
                id: csTabSave
                objectName: "csTabSave"
                controller: rightPane.host.frameController
                boardUnit: rightPane.host.boardUnit
                width: (parent.width - 12 * rightPane.host.boardUnit) / 3
                height: 42 * rightPane.host.boardUnit
                active: rightPane.host.v?.isTabSave ?? true
                toggleTone: true
                text: rightPane.host.v?.labels?.tabSave ?? ""
                onActivated: rightPane.host.searchModel.setRightTabIndex(0)
                KeyNavigation.up: freezesList.count > 0 ? freezesList : rightPane.host.resetBtn
                KeyNavigation.left: rightPane.host.centerPane.hitsList.count > 0 ? rightPane.host.centerPane.hitsList : (rightPane.host.centerPane.freezeToggleBtn.enabled ? rightPane.host.centerPane.freezeToggleBtn : ((rightPane.host.v?.isModeValue ?? true) ? rightPane.host.leftPane.scanBtn : ((rightPane.host.v?.isModeAob ?? false) ? rightPane.host.leftPane.aobKeypadBtn : rightPane.host.leftPane.ptrKeypadBtn)))
                KeyNavigation.right: csTabInspect
                KeyNavigation.down: (rightPane.host.v?.isTabSave ?? true) ? rightTabs.saveEnableBtn : ((rightPane.host.v?.isTabInspect ?? false) ? rightTabs.startWatchBtn : rightTabs.cliRunBtn)
            }
            CheatSearchButton {
                id: csTabInspect
                objectName: "csTabInspect"
                controller: rightPane.host.frameController
                boardUnit: rightPane.host.boardUnit
                width: csTabSave.width
                height: 42 * rightPane.host.boardUnit
                active: rightPane.host.v?.isTabInspect ?? false
                toggleTone: true
                text: rightPane.host.v?.labels?.tabInspect ?? ""
                onActivated: rightPane.host.searchModel.setRightTabIndex(1)
                KeyNavigation.up: freezesList.count > 0 ? freezesList : rightPane.host.backBtn
                KeyNavigation.left: csTabSave
                KeyNavigation.right: csTabCli
                KeyNavigation.down: (rightPane.host.v?.isTabSave ?? true) ? rightTabs.saveEnableBtn : ((rightPane.host.v?.isTabInspect ?? false) ? rightTabs.startWatchBtn : rightTabs.cliRunBtn)
            }
            CheatSearchButton {
                id: csTabCli
                objectName: "csTabCli"
                controller: rightPane.host.frameController
                boardUnit: rightPane.host.boardUnit
                width: csTabSave.width
                height: 42 * rightPane.host.boardUnit
                active: rightPane.host.v?.isTabCli ?? false
                toggleTone: true
                text: rightPane.host.v?.labels?.tabCli ?? ""
                onActivated: rightPane.host.searchModel.setRightTabIndex(2)
                KeyNavigation.up: freezesList.count > 0 ? freezesList : rightPane.host.resumeBtn
                KeyNavigation.left: csTabInspect
                KeyNavigation.down: (rightPane.host.v?.isTabSave ?? true) ? rightTabs.saveEnableBtn : ((rightPane.host.v?.isTabInspect ?? false) ? rightTabs.startWatchBtn : rightTabs.cliRunBtn)
            }
        }

        // Tab body.
        CheatSearchRightTabs {
            id: rightTabs
            host: rightPane.host
            pane: rightPane
            height: rightCol.height - freezeHeader.height - freezeArea.height - tabBar.height - 3 * rightCol.spacing
        }
    }
}
