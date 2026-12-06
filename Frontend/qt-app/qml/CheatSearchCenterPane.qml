pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import EmuSen.Kit as Kit
import EmuSen.App

// Center Cheat Search workbench pane: candidates, ROM hits, and Poke/Freeze bar.
Rectangle {
    id: centerPane
    objectName: "csCenterPane"
    required property var host

    readonly property alias hitsList: hitsList
    readonly property alias romSection: romSection
    readonly property alias romHitsList: romHitsList
    readonly property alias pokeBtn: csPokeBtn
    readonly property alias freezeToggleBtn: csFreezeToggleBtn

    width: 588 * centerPane.host.boardUnit
    height: parent.height
    radius: 18 * centerPane.host.boardUnit
    color: ThemeInk.rowSurface
    border.width: 1 * centerPane.host.boardUnit
    border.color: ThemeInk.hairline

    Column {
        id: centerCol
        anchors.fill: parent
        anchors.margins: 16 * centerPane.host.boardUnit
        spacing: 10 * centerPane.host.boardUnit

        Item {
            id: candHeader
            width: parent.width
            height: 36 * centerPane.host.boardUnit
            CardLine {
                unit: centerPane.host.boardUnit
                boardLine: true
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                text: centerPane.host.v?.labels?.candidatesTitle ?? ""
                color: Kit.Tokens.textStrong
                size: 28
                weight: Font.DemiBold
            }
            Rectangle {
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                height: 34 * centerPane.host.boardUnit
                width: hitsBadgeWords.width + 24 * centerPane.host.boardUnit
                radius: 17 * centerPane.host.boardUnit
                color: Kit.Tokens.inputSurface
                border.width: 1 * centerPane.host.boardUnit
                border.color: ThemeInk.hairline
                CardLine {
                    id: hitsBadgeWords
                    objectName: "csHitsBadge"
                    unit: centerPane.host.boardUnit
                    boardLine: true
                    anchors.centerIn: parent
                    text: centerPane.host.v?.hitsBadge ?? ""
                    color: Kit.Tokens.muted
                    size: 14
                    weight: Font.DemiBold
                }
            }
        }

        // Candidate rows or empty guide.
        Item {
            id: hitsWrap
            width: parent.width
            height: centerCol.height - candHeader.height - (romSection.visible ? romSection.height + centerCol.spacing : 0) - actionBox.height - 2 * centerCol.spacing
            Column {
                visible: (centerPane.host.v?.hits?.length ?? 0) === 0
                anchors.centerIn: parent
                width: parent.width - 32 * centerPane.host.boardUnit
                spacing: 12 * centerPane.host.boardUnit
                CardLine {
                    unit: centerPane.host.boardUnit
                    boardLine: true
                    width: parent.width
                    text: centerPane.host.v?.labels?.guideTitle ?? ""
                    color: Kit.Tokens.textStrong
                    size: 28
                    weight: Font.DemiBold
                    wrapMode: Text.WordWrap
                }
                CardLine {
                    unit: centerPane.host.boardUnit
                    boardLine: true
                    width: parent.width
                    text: centerPane.host.v?.labels?.guideStep1 ?? ""
                    color: ThemeInk.body
                    size: 14
                    wrapMode: Text.WordWrap
                }
                CardLine {
                    unit: centerPane.host.boardUnit
                    boardLine: true
                    width: parent.width
                    text: centerPane.host.v?.labels?.guideStep2 ?? ""
                    color: ThemeInk.body
                    size: 14
                    wrapMode: Text.WordWrap
                }
                CardLine {
                    unit: centerPane.host.boardUnit
                    boardLine: true
                    width: parent.width
                    text: centerPane.host.v?.labels?.guideStep3 ?? ""
                    color: ThemeInk.body
                    size: 14
                    wrapMode: Text.WordWrap
                }
            }

            ListView {
                id: hitsList
                objectName: "csHitsList"
                visible: (centerPane.host.v?.hits?.length ?? 0) > 0
                width: parent.width
                height: Math.max(144 * centerPane.host.boardUnit, Math.floor((hitsWrap.height + 6 * centerPane.host.boardUnit) / (54 * centerPane.host.boardUnit)) * (54 * centerPane.host.boardUnit) - 6 * centerPane.host.boardUnit)
                clip: true
                spacing: 6 * centerPane.host.boardUnit
                keyNavigationEnabled: true
                highlightMoveDuration: 0
                property bool fadeTop: !hitsList.atYBeginning
                property bool fadeBottom: !hitsList.atYEnd
                model: centerPane.host.v?.hits?.length ?? 0
                onCountChanged: if (hitsList.count > 0 && hitsList.currentIndex >= hitsList.count) hitsList.currentIndex = hitsList.count - 1
                delegate: Kit.Walkable {
                    id: hitRow
                    required property int index
                    readonly property var hitData: centerPane.host.v?.hits?.[hitRow.index] ?? null
                    objectName: "csHitRow." + hitRow.index
                    controller: centerPane.host.frameController
                    width: hitsList.width
                    height: 48 * centerPane.host.boardUnit
                    focus: ListView.isCurrentItem
                    onActivated: centerPane.host.searchModel.selectHit(hitRow.index)
                    onActiveFocusChanged: if (activeFocus) {
                        hitsList.currentIndex = hitRow.index
                        if ((centerPane.host.v?.selectedAddr ?? "") !== (hitRow.hitData?.addrHex ?? "")) centerPane.host.searchModel.selectHit(hitRow.index)
                    }
                    Keys.onLeftPressed: centerPane.host.leftPane.scanBtn.forceActiveFocus()
                    Keys.onRightPressed: (csPokeBtn.enabled ? csPokeBtn : (centerPane.host.rightPane.freezesList.count > 0 ? centerPane.host.rightPane.freezesList : centerPane.host.rightPane.tabSave)).forceActiveFocus()
                    Keys.onUpPressed: (e) => {
                        if (hitRow.index === 0) { centerPane.host.mode1.forceActiveFocus(); e.accepted = true }
                        else { e.accepted = false }
                    }
                    Keys.onDownPressed: (e) => {
                        if (hitRow.index === hitsList.count - 1) {
                            (romSection.visible && romHitsList.count > 0 ? romHitsList : (csPokeBtn.enabled ? csPokeBtn : centerPane.host.rightPane.tabSave)).forceActiveFocus()
                            e.accepted = true
                        } else {
                            e.accepted = false
                        }
                    }
                    Rectangle {
                        anchors.fill: parent
                        radius: 10 * centerPane.host.boardUnit
                        color: (hitRow.hitData?.addrHex ?? "") === (centerPane.host.v?.selectedAddr ?? "") ? Qt.alpha(Kit.Tokens.accent, 0.18) : Kit.Tokens.inputSurface
                        border.width: (hitRow.activeFocus ? 2 : 1) * centerPane.host.boardUnit
                        border.color: hitRow.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                        Row {
                            anchors.fill: parent
                            anchors.leftMargin: 12 * centerPane.host.boardUnit
                            anchors.rightMargin: 12 * centerPane.host.boardUnit
                            spacing: 10 * centerPane.host.boardUnit
                            CardLine {
                                width: 140 * centerPane.host.boardUnit
                                anchors.verticalCenter: parent.verticalCenter
                                unit: centerPane.host.boardUnit
                                boardLine: true
                                text: hitRow.hitData?.addrHex ?? ""
                                color: Kit.Tokens.accent
                                size: 14
                                weight: Font.DemiBold
                            }
                            CardLine {
                                width: 130 * centerPane.host.boardUnit
                                anchors.verticalCenter: parent.verticalCenter
                                unit: centerPane.host.boardUnit
                                boardLine: true
                                text: hitRow.hitData?.value ?? ""
                                color: Kit.Tokens.textStrong
                                size: 14
                                weight: Font.DemiBold
                                elide: Text.ElideRight
                            }
                            CardLine {
                                width: 124 * centerPane.host.boardUnit
                                anchors.verticalCenter: parent.verticalCenter
                                unit: centerPane.host.boardUnit
                                boardLine: true
                                text: hitRow.hitData?.prev ?? ""
                                color: Kit.Tokens.muted
                                size: 14
                                elide: Text.ElideRight
                            }
                            CardLine {
                                width: 98 * centerPane.host.boardUnit
                                anchors.verticalCenter: parent.verticalCenter
                                unit: centerPane.host.boardUnit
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

        // ROM AoB hits (rendered when non-empty).
        Column {
            id: romSection
            objectName: "csRomHitsBox"
            visible: (centerPane.host.v?.romHits?.length ?? 0) > 0
            width: parent.width
            height: 184 * centerPane.host.boardUnit
            spacing: 6 * centerPane.host.boardUnit
            CardLine {
                unit: centerPane.host.boardUnit
                boardLine: true
                text: centerPane.host.v?.labels?.romHitsHeader ?? ""
                color: Kit.Tokens.muted
                size: 14
                weight: Font.DemiBold
            }
            ListView {
                id: romHitsList
                objectName: "csRomHitsList"
                width: parent.width
                height: parent.height - 38 * centerPane.host.boardUnit
                clip: true
                spacing: 4 * centerPane.host.boardUnit
                keyNavigationEnabled: true
                model: centerPane.host.v?.romHits?.length ?? 0
                delegate: Kit.Walkable {
                    id: romRow
                    required property int index
                    readonly property var romData: centerPane.host.v?.romHits?.[romRow.index] ?? null
                    objectName: "csRomHitRow." + romRow.index
                    controller: centerPane.host.frameController
                    width: romHitsList.width
                    height: 40 * centerPane.host.boardUnit
                    focus: ListView.isCurrentItem
                    onActivated: centerPane.host.searchModel.selectRomHit(romRow.index)
                    Keys.onLeftPressed: centerPane.host.leftPane.romScanBtn.forceActiveFocus()
                    Keys.onRightPressed: (centerPane.host.rightPane.freezesList.count > 0 ? centerPane.host.rightPane.freezesList : centerPane.host.rightPane.tabSave).forceActiveFocus()
                    Keys.onUpPressed: (e) => {
                        if (romRow.index === 0) { (hitsList.count > 0 ? hitsList : centerPane.host.mode1).forceActiveFocus(); e.accepted = true }
                        else { e.accepted = false }
                    }
                    Keys.onDownPressed: (e) => {
                        if (romRow.index === romHitsList.count - 1) {
                            (csPokeBtn.enabled ? csPokeBtn : (centerPane.host.rightPane.freezesList.count > 0 ? centerPane.host.rightPane.freezesList : centerPane.host.rightPane.tabSave)).forceActiveFocus()
                            e.accepted = true
                        } else {
                            e.accepted = false
                        }
                    }
                    Rectangle {
                        anchors.fill: parent
                        radius: 8 * centerPane.host.boardUnit
                        color: Kit.Tokens.inputSurface
                        border.width: (romRow.activeFocus ? 2 : 1) * centerPane.host.boardUnit
                        border.color: romRow.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                        CardLine {
                            unit: centerPane.host.boardUnit
                            boardLine: true
                            anchors.left: parent.left
                            anchors.leftMargin: 12 * centerPane.host.boardUnit
                            anchors.right: parent.right
                            anchors.rightMargin: 12 * centerPane.host.boardUnit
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

        // Selected address action bar + inline Poke bar.
        Column {
            id: actionBox
            width: parent.width
            spacing: 8 * centerPane.host.boardUnit
            Rectangle {
                width: parent.width
                height: 50 * centerPane.host.boardUnit
                radius: 12 * centerPane.host.boardUnit
                color: Kit.Tokens.inputSurface
                border.width: 1 * centerPane.host.boardUnit
                border.color: ThemeInk.hairline
                CardLine {
                    objectName: "csSelectedBanner"
                    unit: centerPane.host.boardUnit
                    boardLine: true
                    anchors.left: parent.left
                    anchors.leftMargin: 12 * centerPane.host.boardUnit
                    anchors.right: actionBtns.left
                    anchors.rightMargin: 10 * centerPane.host.boardUnit
                    anchors.verticalCenter: parent.verticalCenter
                    text: centerPane.host.v?.selectedBanner ?? ""
                    color: Kit.Tokens.textStrong
                    size: 14
                    weight: Font.DemiBold
                    elide: Text.ElideRight
                }
                Row {
                    id: actionBtns
                    anchors.right: parent.right
                    anchors.rightMargin: 6 * centerPane.host.boardUnit
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 6 * centerPane.host.boardUnit
                    CheatSearchButton {
                        id: csPokeBtn
                        objectName: "csPokeBtn"
                        controller: centerPane.host.frameController
                        boardUnit: centerPane.host.boardUnit
                        width: 100 * centerPane.host.boardUnit
                        height: 36 * centerPane.host.boardUnit
                        enabled: centerPane.host.v?.hasSelected ?? false
                        boxOpacity: csPokeBtn.enabled ? 1.0 : 0.4
                        fillColor: Kit.Tokens.surface
                        text: centerPane.host.v?.labels?.pokeAction ?? ""
                        onActivated: centerPane.host.searchModel.openPoke(centerPane.host.v?.selectedAddr ?? "", centerPane.host.v?.selectedVal ?? "")
                        KeyNavigation.up: romSection.visible && romHitsList.count > 0 ? romHitsList : (hitsList.count > 0 ? hitsList : centerPane.host.mode1)
                        KeyNavigation.left: centerPane.host.leftPane.scanBtn
                        KeyNavigation.right: csFreezeToggleBtn.enabled ? csFreezeToggleBtn : (centerPane.host.rightPane.freezesList.count > 0 ? centerPane.host.rightPane.freezesList : centerPane.host.rightPane.tabSave)
                        KeyNavigation.down: (centerPane.host.v?.pokeOpen ?? false) ? csPokeApplyBtn : csPokeBtn
                    }
                    CheatSearchButton {
                        id: csFreezeToggleBtn
                        objectName: "csFreezeToggleBtn"
                        controller: centerPane.host.frameController
                        boardUnit: centerPane.host.boardUnit
                        width: 118 * centerPane.host.boardUnit
                        height: 36 * centerPane.host.boardUnit
                        enabled: centerPane.host.v?.hasSelected ?? false
                        active: centerPane.host.v?.selectedFrozen ?? false
                        toggleTone: true
                        boxOpacity: csFreezeToggleBtn.enabled ? 1.0 : 0.4
                        fillColor: (centerPane.host.v?.selectedFrozen ?? false) ? Kit.Tokens.accent : Kit.Tokens.surface
                        text: (centerPane.host.v?.selectedFrozen ?? false) ? (centerPane.host.v?.labels?.unfreezeAction ?? "") : (centerPane.host.v?.labels?.freezeAction ?? "")
                        onActivated: centerPane.host.searchModel.toggleFreeze(centerPane.host.v?.selectedAddr ?? "", centerPane.host.v?.selectedVal ?? "")
                        KeyNavigation.up: romSection.visible && romHitsList.count > 0 ? romHitsList : (hitsList.count > 0 ? hitsList : centerPane.host.mode1)
                        KeyNavigation.left: csPokeBtn.enabled ? csPokeBtn : (hitsList.count > 0 ? hitsList : centerPane.host.leftPane.scanBtn)
                        KeyNavigation.right: centerPane.host.rightPane.freezesList.count > 0 ? centerPane.host.rightPane.freezesList : centerPane.host.rightPane.tabSave
                        KeyNavigation.down: (centerPane.host.v?.pokeOpen ?? false) ? csPokeCancelBtn : csFreezeToggleBtn
                    }
                }
            }

            Row {
                visible: centerPane.host.v?.pokeOpen ?? false
                width: parent.width
                spacing: 8 * centerPane.host.boardUnit
                TextField {
                    id: csPokeInput
                    objectName: "csPokeInput"
                    width: parent.width - 240 * centerPane.host.boardUnit
                    height: 46 * centerPane.host.boardUnit
                    topPadding: 4 * centerPane.host.boardUnit
                    bottomPadding: 4 * centerPane.host.boardUnit
                    leftPadding: 10 * centerPane.host.boardUnit
                    rightPadding: 10 * centerPane.host.boardUnit
                    verticalAlignment: TextInput.AlignVCenter
                    text: centerPane.host.v?.pokeText ?? ""
                    placeholderText: centerPane.host.v?.labels?.pokePlaceholder ?? ""
                    color: Kit.Tokens.textStrong
                    placeholderTextColor: Kit.Tokens.muted
                    font.pixelSize: 14 * centerPane.host.boardUnit
                    onTextEdited: centerPane.host.searchModel.setPokeText(text)
                    Keys.onUpPressed: csPokeBtn.forceActiveFocus()
                    background: Rectangle {
                        radius: 8 * centerPane.host.boardUnit
                        color: Kit.Tokens.inputSurface
                        border.width: (csPokeInput.activeFocus ? 2 : 1) * centerPane.host.boardUnit
                        border.color: csPokeInput.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                    }
                }
                CheatSearchButton {
                    id: csPokeApplyBtn
                    objectName: "csPokeApplyBtn"
                    controller: centerPane.host.frameController
                    boardUnit: centerPane.host.boardUnit
                    width: 108 * centerPane.host.boardUnit
                    height: 46 * centerPane.host.boardUnit
                    primary: true
                    text: centerPane.host.v?.labels?.pokeApply ?? ""
                    textWeight: Font.DemiBold
                    onActivated: {
                        centerPane.host.searchModel.applyPoke()
                        csPokeBtn.forceActiveFocus()
                    }
                    KeyNavigation.up: csPokeBtn
                    KeyNavigation.right: csPokeCancelBtn
                }
                CheatSearchButton {
                    id: csPokeCancelBtn
                    objectName: "csPokeCancelBtn"
                    controller: centerPane.host.frameController
                    boardUnit: centerPane.host.boardUnit
                    width: 116 * centerPane.host.boardUnit
                    height: 44 * centerPane.host.boardUnit
                    text: centerPane.host.v?.labels?.pokeCancel ?? ""
                    onActivated: {
                        centerPane.host.searchModel.cancelPoke()
                        csPokeBtn.forceActiveFocus()
                    }
                    KeyNavigation.up: csFreezeToggleBtn
                    KeyNavigation.left: csPokeApplyBtn
                }
            }
        }
    }
}
