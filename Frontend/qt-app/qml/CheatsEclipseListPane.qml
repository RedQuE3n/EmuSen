pragma ComponentBehavior: Bound
import QtQuick
import QtQml.Models
import EmuSen.Kit as Kit

// Middle column: filter bar, grouped cheat rows, and quick actions (x: 340, y: 222, w: 816).
Item {
    id: pane
    objectName: "leftColumn"
    required property var host
    required property var rowsModel

    readonly property int zoneCode: pane.host.zoneCode
    readonly property int focusedFlatIndex: pane.host.focusedFlatIndex
    onZoneCodeChanged: {
        if (pane.zoneCode === 3 && pane.focusedFlatIndex >= 0 && pane.focusedFlatIndex < pane.rowsModel.count)
            cheatsFlick.positionViewAtIndex(pane.focusedFlatIndex, ListView.Contain)
    }
    onFocusedFlatIndexChanged: {
        if (pane.focusedFlatIndex >= 0 && pane.focusedFlatIndex < pane.rowsModel.count)
            cheatsFlick.positionViewAtIndex(pane.focusedFlatIndex, ListView.Contain)
    }

    x: 340 * host.unit
    y: 222 * host.unit
    width: 816 * host.unit
    height: parent.height - 222 * host.unit - 94 * host.unit

    Item {
        id: filterBar
        objectName: "filterBar"
        visible: pane.host.view?.hasGame === true
        x: 0
        y: 0
        width: parent.width
        height: 48 * pane.host.unit

        Row {
            anchors.left: parent.left
            y: (parent.height - height) / 2
            spacing: 10 * pane.host.unit

            Repeater {
                model: pane.host.view?.filters ?? null
                Item {
                    id: pillItem
                    required property var modelData
                    objectName: pillItem.modelData.objectName ?? ""
                    width: pillRow.implicitWidth + 36 * pane.host.unit
                    height: 42 * pane.host.unit

                    Kit.FocusRing {
                        anchors.fill: parent
                        visible: pane.host.zoneCode === 2 && pane.host.ringAllowed && pillItem.modelData.focused === true
                        radius: 21 * pane.host.unit
                        gap: 3 * pane.host.unit
                        thickness: 2 * pane.host.unit
                        glowColor: Kit.Tokens.glowColor
                        glowBlur: 24 * pane.host.unit
                        glowSpread: 4 * pane.host.unit
                        pixelScale: pane.host.pixelScale
                    }

                    Rectangle {
                        anchors.fill: parent
                        radius: 21 * pane.host.unit
                        color: pillItem.modelData.active ? pane.host.raisedColor : Qt.alpha(pane.host.cardColor, 0.85)
                        border.width: pillItem.modelData.active ? 1.5 * pane.host.unit : 1 * pane.host.unit
                        border.color: pillItem.modelData.active ? Qt.alpha(pane.host.coronaColor, 0.55) : pane.host.hairlineColor
                    }

                    Row {
                        id: pillRow
                        x: 18 * pane.host.unit
                        y: (parent.height - height) / 2
                        spacing: 8 * pane.host.unit

                        CardLine {
                            objectName: pillItem.modelData.labelObjectName ?? ""
                            y: (pillRow.height - height) / 2
                            unit: pane.host.unit
                            boardLine: true
                            text: pillItem.modelData.label ?? ""
                            size: 16.5
                            weight: pillItem.modelData.active ? Font.DemiBold : Font.Normal
                            color: pillItem.modelData.active ? pane.host.inkColor : pane.host.mutedColor
                        }
                        CardLine {
                            y: (pillRow.height - height) / 2
                            unit: pane.host.unit
                            boardLine: true
                            text: pillItem.modelData.count ?? ""
                            family: Kit.Tokens.faceCode
                            size: 14.5
                            weight: Font.DemiBold
                            color: pillItem.modelData.active ? pane.host.coronaColor : pane.host.dimColor
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        onClicked: pane.host.tool.eclipseActCode(6, pillItem.modelData.key ?? "")
                    }
                }
            }
        }

        CardLine {
            objectName: "sortCaption"
            anchors.right: parent.right
            y: (parent.height - height) / 2
            unit: pane.host.unit
            boardLine: true
            text: pane.host.view?.sortCaption ?? ""
            size: 16
            color: pane.host.dimColor
        }
    }

    ListView {
        id: cheatsFlick
        objectName: "cheatsFlick"
        x: -8 * pane.host.unit
        y: 56 * pane.host.unit
        width: parent.width + 16 * pane.host.unit
        height: parent.height - 56 * pane.host.unit - 56 * pane.host.unit
        topMargin: 8 * pane.host.unit
        bottomMargin: 8 * pane.host.unit
        leftMargin: 8 * pane.host.unit
        rightMargin: 8 * pane.host.unit
        spacing: 9 * pane.host.unit
        reuseItems: true
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        readonly property int targetFocusIndex: pane.host.focusedFlatIndex >= 0 && pane.host.focusedFlatIndex < pane.rowsModel.count ? pane.host.focusedFlatIndex : -1
        model: pane.rowsModel
        Binding {
            target: cheatsFlick
            property: "currentIndex"
            value: cheatsFlick.targetFocusIndex
        }
        onCountChanged: {
            if (cheatsFlick.currentIndex !== cheatsFlick.targetFocusIndex) cheatsFlick.currentIndex = cheatsFlick.targetFocusIndex
            if (cheatsFlick.targetFocusIndex >= 0) cheatsFlick.positionViewAtIndex(cheatsFlick.targetFocusIndex, ListView.Contain)
        }
        onCurrentIndexChanged: {
            if (cheatsFlick.currentIndex !== cheatsFlick.targetFocusIndex) cheatsFlick.currentIndex = cheatsFlick.targetFocusIndex
            if (cheatsFlick.currentIndex >= 0) cheatsFlick.positionViewAtIndex(cheatsFlick.currentIndex, ListView.Contain)
        }

        Rectangle {
            visible: pane.rowsModel.count === 0
            x: 8 * pane.host.unit
            y: 8 * pane.host.unit
            width: cheatsFlick.width - 16 * pane.host.unit
            height: 112 * pane.host.unit
            radius: 16 * pane.host.unit
            color: pane.host.cardColor
            border.width: 1 * pane.host.unit
            border.color: pane.host.hairlineColor

            CardLine {
                anchors.centerIn: parent
                unit: pane.host.unit
                boardLine: true
                text: pane.host.view?.emptyStateWords ?? ""
                size: 18
                color: pane.host.mutedColor
            }
        }

        delegate: DelegateChooser {
            role: "kind"

            DelegateChoice {
                roleValue: 0
                delegate: Item {
                    id: groupHeadItem
                    required property var model
                    readonly property var itemData: groupHeadItem.model.item
                    readonly property bool isFirst: groupHeadItem.itemData.first === true
                    width: cheatsFlick.width - 16 * pane.host.unit
                    height: (groupHeadItem.isFirst ? 19 : 28) * pane.host.unit
                    CardLine {
                        objectName: groupHeadItem.itemData.objectName ?? ""
                        x: 6 * pane.host.unit
                        y: groupHeadItem.isFirst ? 0 : 9 * pane.host.unit
                        unit: pane.host.unit
                        boardLine: true
                        text: groupHeadItem.itemData.title ?? ""
                        size: 13
                        weight: Font.DemiBold
                        spacing: 2.08
                        capitalization: Font.AllUppercase
                        color: pane.host.roseColor
                    }
                }
            }

            DelegateChoice {
                roleValue: 1
                delegate: Item {
                    id: cheatRowItem
                    required property int index
                    required property var model
                    readonly property var modelData: cheatRowItem.model.item
                    readonly property bool rowFocused: pane.host.zoneCode === 3 && pane.host.ringAllowed && (cheatRowItem.modelData.key ?? "") === pane.host.focusedOrigKey
                    objectName: cheatRowItem.modelData.objectName ?? ""
                    width: cheatsFlick.width - 16 * pane.host.unit
                    height: 70 * pane.host.unit

                    Kit.FocusRing {
                        objectName: cheatRowItem.modelData.ringObjectName ?? ""
                        anchors.fill: parent
                        visible: cheatRowItem.rowFocused
                        radius: 16 * pane.host.unit
                        gap: 3 * pane.host.unit
                        thickness: 2.5 * pane.host.unit
                        glowColor: Kit.Tokens.glowColor
                        glowBlur: 38 * pane.host.unit
                        glowSpread: 7 * pane.host.unit
                        pixelScale: pane.host.pixelScale
                    }

                    Rectangle {
                        objectName: cheatRowItem.modelData.bgObjectName ?? ""
                        anchors.fill: parent
                        radius: 16 * pane.host.unit
                        color: cheatRowItem.rowFocused ? pane.host.raisedColor : pane.host.cardColor
                        border.width: cheatRowItem.rowFocused ? 0 : 1 * pane.host.unit
                        border.color: pane.host.hairlineColor
                    }

                    MouseArea {
                        anchors.fill: parent
                        onClicked: pane.host.tool.eclipseFocusCore(cheatRowItem.modelData.key ?? "")
                    }

                    Item {
                        x: 22 * pane.host.unit
                        anchors.top: parent.top
                        anchors.bottom: parent.bottom
                        width: parent.width - 44 * pane.host.unit

                        Item {
                            id: rowSwitchBox
                            x: 0
                            y: (parent.height - height) / 2
                            width: 62 * pane.host.unit
                            height: 34 * pane.host.unit

                            Rectangle {
                                anchors.fill: parent
                                radius: 17 * pane.host.unit
                                color: cheatRowItem.modelData.on === true ? pane.host.coronaColor : pane.host.hairlineColor
                                border.width: cheatRowItem.modelData.on === true ? 0 : 1 * pane.host.unit
                                border.color: pane.host.outlineColor

                                Rectangle {
                                    x: cheatRowItem.modelData.on === true ? 32 * pane.host.unit : 3 * pane.host.unit
                                    y: (parent.height - height) / 2
                                    width: 26 * pane.host.unit
                                    height: 26 * pane.host.unit
                                    radius: 13 * pane.host.unit
                                    color: cheatRowItem.modelData.on === true ? pane.host.overAccentColor : pane.host.dimColor
                                }
                            }

                            MouseArea {
                                anchors.fill: parent
                                onClicked: pane.host.tool.eclipseActCode(0, cheatRowItem.modelData.key ?? "")
                            }
                        }

                        CardLine {
                            x: rowSwitchBox.width + 14 * pane.host.unit
                            y: (parent.height - height) / 2
                            width: 220 * pane.host.unit
                            unit: pane.host.unit
                            boardLine: true
                            text: cheatRowItem.modelData.name ?? ""
                            size: 18
                            weight: Font.DemiBold
                            color: pane.host.inkColor
                            elide: Text.ElideRight
                        }

                        CardLine {
                            id: rowDesc
                            x: rowSwitchBox.width + 14 * pane.host.unit + 220 * pane.host.unit + 12 * pane.host.unit
                            y: (parent.height - height) / 2
                            width: Math.max(0, rowBadgeBox.x - x - 12 * pane.host.unit)
                            unit: pane.host.unit
                            boardLine: true
                            text: cheatRowItem.modelData.desc ?? ""
                            size: 14
                            color: pane.host.mutedColor
                            elide: Text.ElideRight
                        }

                        Rectangle {
                            id: rowBadgeBox
                            x: rowCodeLine.x - width - 12 * pane.host.unit
                            y: (parent.height - height) / 2
                            width: rowBadgeText.implicitWidth + 18 * pane.host.unit
                            height: 26 * pane.host.unit
                            radius: 13 * pane.host.unit
                            color: cheatRowItem.modelData.isLiveRam === true ? Qt.alpha(pane.host.coronaColor, 0.12) : Qt.alpha(pane.host.roseColor, 0.10)
                            border.width: 1 * pane.host.unit
                            border.color: cheatRowItem.modelData.isLiveRam === true ? Qt.alpha(pane.host.coronaColor, 0.36) : Qt.alpha(pane.host.roseColor, 0.28)

                            CardLine {
                                id: rowBadgeText
                                anchors.centerIn: parent
                                unit: pane.host.unit
                                boardLine: true
                                text: cheatRowItem.modelData.badge ?? ""
                                size: 12
                                weight: Font.DemiBold
                                spacing: 0.26
                                color: cheatRowItem.modelData.isLiveRam === true ? pane.host.coronaColor : pane.host.roseColor
                            }
                        }

                        CardLine {
                            id: rowCodeLine
                            anchors.right: parent.right
                            y: (parent.height - height) / 2
                            width: 126 * pane.host.unit
                            unit: pane.host.unit
                            boardLine: true
                            text: cheatRowItem.modelData.code ?? ""
                            family: Kit.Tokens.faceCode
                            size: 15.5
                            weight: Font.Bold
                            spacing: 0.68
                            horizontalAlignment: Text.AlignRight
                            elide: Text.ElideRight
                            color: pane.host.coronaColor
                        }
                    }
                }
            }
        }
    }

    // Bottom middle-pane action bar (Zone 4: Apply, + Add, Load .cht, Save .cht, Remove, Disable All).
    Row {
        objectName: "cheatsMiddleActions"
        visible: pane.host.view?.hasGame === true
        anchors.left: parent.left
        anchors.bottom: parent.bottom
        height: 44 * pane.host.unit
        spacing: 8 * pane.host.unit

        CheatsEclipsePillButton {
            id: applyBtnWrap
            objectName: "cheatsApplyBtn"
            host: pane.host
            minPillWidth: 106 * pane.host.unit
            horizontalPadding: 32 * pane.host.unit
            focused: pane.host.zoneCode === 4 && pane.host.ringAllowed && pane.host.midActionCursor === 0
            fillColor: pane.host.pendingApply ? Kit.Tokens.accent : pane.host.raisedColor
            borderWidth: applyBtnWrap.focused ? 2 * pane.host.unit : (pane.host.pendingApply ? 1.5 * pane.host.unit : 1 * pane.host.unit)
            borderColor: applyBtnWrap.focused ? pane.host.coronaColor : (pane.host.pendingApply ? pane.host.coronaColor : pane.host.outlineColor)
            label: pane.host.view?.applyLabel ?? ""
            textSize: 14.5
            textColor: pane.host.pendingApply ? pane.host.overAccentColor : pane.host.inkColor
            onActivated: pane.host.tool.eclipseActCode(28, "")
        }

        CheatsEclipsePillButton {
            objectName: "cheatsAddBtn"
            host: pane.host
            coronaTone: true
            minPillWidth: 88 * pane.host.unit
            focused: pane.host.zoneCode === 4 && pane.host.ringAllowed && pane.host.midActionCursor === 1
            label: pane.host.view?.ui?.addLabel ?? ""
            onActivated: pane.host.tool.eclipseActCode(4, "")
        }

        CheatsEclipsePillButton {
            objectName: "cheatsLoadChtBtn"
            host: pane.host
            minPillWidth: 106 * pane.host.unit
            focused: pane.host.zoneCode === 4 && pane.host.ringAllowed && pane.host.midActionCursor === 2
            label: pane.host.view?.ui?.loadChtLabel ?? ""
            onActivated: pane.host.tool.eclipseActCode(33, "")
        }

        CheatsEclipsePillButton {
            objectName: "cheatsSaveChtBtn"
            host: pane.host
            minPillWidth: 106 * pane.host.unit
            focused: pane.host.zoneCode === 4 && pane.host.ringAllowed && pane.host.midActionCursor === 3
            label: pane.host.view?.ui?.saveChtLabel ?? ""
            onActivated: pane.host.tool.eclipseActCode(37, "")
        }

        CheatsEclipsePillButton {
            id: removeBtnWrap
            objectName: "cheatsRemoveBtn"
            host: pane.host
            dangerTone: true
            minPillWidth: 96 * pane.host.unit
            actionEnabled: pane.host.view?.canRemoveFocused === true
            dimWhenDisabled: true
            focused: pane.host.zoneCode === 4 && pane.host.ringAllowed && pane.host.midActionCursor === 4 && removeBtnWrap.actionEnabled
            label: pane.host.view?.ui?.removeLabel ?? ""
            onActivated: pane.host.tool.eclipseActCode(35, "")
        }

        CheatsEclipsePillButton {
            id: disableAllWrap
            objectName: "cheatsDisableAllBtn"
            host: pane.host
            dangerTone: true
            minPillWidth: 112 * pane.host.unit
            actionEnabled: pane.host.view?.canDisableAll === true
            dimWhenDisabled: true
            focused: pane.host.zoneCode === 4 && pane.host.ringAllowed && pane.host.midActionCursor === 5 && disableAllWrap.actionEnabled
            label: pane.host.view?.ui?.disableAllLabel ?? ""
            onActivated: pane.host.tool.eclipseActCode(30, "")
        }
    }
}
