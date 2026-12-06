pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.App

// Left Controllers workspace sidebar: sub-view navigation, mode/profile/seat selectors, and console list.
Rectangle {
    id: sideNav
    objectName: "ctrlSideNav"
    required property var host

    radius: 20 * sideNav.host.px
    color: ThemeInk.glass
    border.width: 1 * sideNav.host.px
    border.color: ThemeInk.hairline

    Flickable {
        id: sideFlick
        objectName: "ctrlSidebarFlick"
        anchors.fill: parent
        anchors.margins: 16 * sideNav.host.px
        contentHeight: sideCol.height
        clip: true
        readonly property string trackedConsole: sideNav.host.consoleKey
        readonly property int trackedSideCursor: sideNav.host.sideFocused ? (sideNav.host.board.sideCursor ?? 0) : -1
        onTrackedConsoleChanged: {
            const list = sideNav.host.board.allConsoles ?? []
            const idx = list.findIndex((c) => c.key === sideFlick.trackedConsole)
            if (idx < 0) return
            const top = consoleListCol.mapToItem(sideCol, 0, idx * 40 * sideNav.host.px).y
            const maxY = Math.max(0, sideFlick.contentHeight - sideFlick.height)
            if (top < sideFlick.contentY) sideFlick.contentY = Math.max(0, top)
            else if (top + 36 * sideNav.host.px > sideFlick.contentY + sideFlick.height) sideFlick.contentY = Math.min(maxY, top + 36 * sideNav.host.px - sideFlick.height)
        }
        onTrackedSideCursorChanged: {
            if (sideFlick.trackedSideCursor < 0) return
            const kind = sideNav.host.board.sideFocusedKind ?? 0
            const idx = sideNav.host.board.sideFocusedIdx ?? 0
            let targetItem = sideCol
            let offsetY = 0
            let itemH = 40 * sideNav.host.px
            if (kind === 1) { targetItem = sideNavCol; offsetY = idx * 46 * sideNav.host.px; itemH = 40 * sideNav.host.px }
            else if (kind === 2) { targetItem = sideModeRow; offsetY = 0; itemH = 34 * sideNav.host.px }
            else if (kind === 3) { targetItem = sideProfCol; offsetY = idx * 40 * sideNav.host.px; itemH = 34 * sideNav.host.px }
            else if (kind === 4) { targetItem = sideProfActions; offsetY = 0; itemH = 30 * sideNav.host.px }
            else if (kind === 5) { targetItem = sidePlayerFlow; offsetY = Math.floor(idx / 4) * 40 * sideNav.host.px; itemH = 34 * sideNav.host.px }
            else if (kind === 6) { targetItem = consoleListCol; offsetY = idx * 40 * sideNav.host.px; itemH = 36 * sideNav.host.px }
            const top = targetItem.mapToItem(sideCol, 0, offsetY).y
            const maxY = Math.max(0, sideFlick.contentHeight - sideFlick.height)
            if (top < sideFlick.contentY) sideFlick.contentY = Math.max(0, top)
            else if (top + itemH > sideFlick.contentY + sideFlick.height) sideFlick.contentY = Math.min(maxY, top + itemH - sideFlick.height)
        }

        Column {
            id: sideCol
            width: parent.width
            spacing: 12 * sideNav.host.px

            Rectangle {
                objectName: "ctrlBackOverview"
                visible: !sideNav.host.fromCard
                width: parent.width
                height: 36 * sideNav.host.px
                radius: 10 * sideNav.host.px
                color: Qt.rgba(1, 1, 1, 0.04)
                border.width: 1 * sideNav.host.px
                border.color: ThemeInk.hairline
                CardLine {
                    anchors.verticalCenter: parent.verticalCenter
                    x: 12 * sideNav.host.px
                    unit: sideNav.host.px
                    boardLine: true
                    text: sideNav.host.ui.backOverview ?? ""
                    size: 13
                    color: Kit.Tokens.muted
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: sideNav.host.settings.bindingSettings()
                }
            }

            CardLine { unit: sideNav.host.px; boardLine: true; text: sideNav.host.ui.setupHeading ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.dim }

            Column {
                id: sideNavCol
                width: parent.width
                spacing: 6 * sideNav.host.px
                Repeater {
                    model: sideNav.host.sideNavItems
                    Rectangle {
                        id: navBtn
                        required property int index
                        required property var modelData
                        readonly property bool active: navBtn.modelData.active === true
                        readonly property bool focused: navBtn.modelData.focused === true
                        objectName: "ctrlNav." + navBtn.index
                        width: parent.width
                        height: 40 * sideNav.host.px
                        radius: 12 * sideNav.host.px
                        color: (navBtn.active || navBtn.focused) ? Kit.Tokens.surfaceRaised : "transparent"
                        border.width: navBtn.focused ? 2 * sideNav.host.px : (navBtn.active ? 1 * sideNav.host.px : 0)
                        border.color: Kit.Tokens.accent
                        opacity: sideNav.host.fromCard && !navBtn.active ? 0.45 : 1.0

                        CardLine {
                            anchors.verticalCenter: parent.verticalCenter
                            x: 12 * sideNav.host.px
                            unit: sideNav.host.px
                            boardLine: true
                            text: navBtn.modelData.label ?? ""
                            size: 14
                            weight: (navBtn.active || navBtn.focused) ? Font.Bold : Font.DemiBold
                            color: (navBtn.active || navBtn.focused) ? Kit.Tokens.text : Kit.Tokens.muted
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            enabled: !sideNav.host.fromCard
                            onClicked: sideNav.host.settings.bindingSetSub(navBtn.modelData.id ?? "")
                        }
                    }
                }
            }

            // Mapping-specific context selectors.
            Column {
                visible: sideNav.host.subIndex === 1
                width: parent.width
                spacing: 10 * sideNav.host.px

                Rectangle { width: parent.width; height: 1 * sideNav.host.px; color: ThemeInk.hairline }

                // Gamepad / Keyboard Mode Toggle.
                Row {
                    id: sideModeRow
                    width: parent.width
                    spacing: 6 * sideNav.host.px
                    Rectangle {
                        objectName: "ctrlModePad"
                        width: (parent.width - 6 * sideNav.host.px) / 2
                        height: 34 * sideNav.host.px
                        radius: 17 * sideNav.host.px
                        color: !sideNav.host.keysMode ? Kit.Tokens.accent : ThemeInk.rowSurface
                        border.width: sideNav.host.board.modePadFocused === true ? 2 * sideNav.host.px : 0
                        border.color: sideNav.host.board.modePadFocused === true ? (!sideNav.host.keysMode ? Kit.Tokens.text : Kit.Tokens.accent) : "transparent"
                        CardLine {
                            anchors.centerIn: parent; unit: sideNav.host.px; boardLine: true; text: sideNav.host.ui.gamepadTab ?? ""; size: 13
                            weight: Font.Bold; color: !sideNav.host.keysMode ? Kit.Tokens.overAccent : Kit.Tokens.text
                        }
                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: sideNav.host.settings.bindingSetMode(false) }
                    }
                    Rectangle {
                        objectName: "ctrlModeKey"
                        width: (parent.width - 6 * sideNav.host.px) / 2
                        height: 34 * sideNav.host.px
                        radius: 17 * sideNav.host.px
                        color: sideNav.host.keysMode ? Kit.Tokens.accent : ThemeInk.rowSurface
                        border.width: sideNav.host.board.modeKeyFocused === true ? 2 * sideNav.host.px : 0
                        border.color: sideNav.host.board.modeKeyFocused === true ? (sideNav.host.keysMode ? Kit.Tokens.text : Kit.Tokens.accent) : "transparent"
                        CardLine {
                            anchors.centerIn: parent; unit: sideNav.host.px; boardLine: true; text: sideNav.host.ui.keyboardTab ?? ""; size: 13
                            weight: Font.Bold; color: sideNav.host.keysMode ? Kit.Tokens.overAccent : Kit.Tokens.text
                        }
                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: sideNav.host.settings.bindingSetMode(true) }
                    }
                }

                // Profiles List.
                Column {
                    visible: !sideNav.host.keysMode
                    width: parent.width
                    spacing: 6 * sideNav.host.px
                    CardLine { unit: sideNav.host.px; boardLine: true; text: sideNav.host.ui.profileHeading ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.dim }
                    Column {
                        id: sideProfCol
                        width: parent.width
                        spacing: 6 * sideNav.host.px
                        Repeater {
                            model: sideNav.host.profilesList
                            Rectangle {
                                id: profRow
                                required property int index
                                required property var modelData
                                objectName: "ctrlProfile." + profRow.index
                                width: parent.width
                                height: 34 * sideNav.host.px
                                radius: 10 * sideNav.host.px
                                color: (profRow.modelData.active === true || profRow.modelData.focused === true) ? Kit.Tokens.surfaceRaised : ThemeInk.rowSurface
                                border.width: profRow.modelData.focused === true ? 2 * sideNav.host.px : (profRow.modelData.active === true ? 1 * sideNav.host.px : 0)
                                border.color: Kit.Tokens.accent

                                Row {
                                    anchors.fill: parent
                                    anchors.leftMargin: 10 * sideNav.host.px
                                    anchors.rightMargin: 10 * sideNav.host.px
                                    spacing: 6 * sideNav.host.px
                                    CardLine {
                                        width: parent.width - 66 * sideNav.host.px
                                        anchors.verticalCenter: parent.verticalCenter
                                        elide: Text.ElideRight
                                        unit: sideNav.host.px
                                        boardLine: true
                                        text: profRow.modelData.name ?? ""
                                        size: 13
                                        weight: profRow.modelData.active === true ? Font.Bold : Font.Normal
                                        color: Kit.Tokens.text
                                    }
                                    CardLine {
                                        visible: profRow.modelData.isDefault === true
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: sideNav.host.px
                                        boardLine: true
                                        text: sideNav.host.ui.startsBadge ?? ""
                                        size: 11
                                        color: Kit.Tokens.accent
                                    }
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: sideNav.host.settings.bindingSetProfile(profRow.modelData.name ?? "")
                                }
                            }
                        }
                    }
                    Row {
                        id: sideProfActions
                        width: parent.width
                        spacing: 6 * sideNav.host.px
                        Rectangle {
                            objectName: "ctrlNewProfileBtn"
                            width: (parent.width - 12 * sideNav.host.px) / 3
                            height: 30 * sideNav.host.px
                            radius: 10 * sideNav.host.px
                            color: sideNav.host.board.newProfileFocused === true ? Kit.Tokens.surfaceRaised : ThemeInk.rowSurface
                            border.width: sideNav.host.board.newProfileFocused === true ? 2 * sideNav.host.px : 1 * sideNav.host.px
                            border.color: sideNav.host.board.newProfileFocused === true ? Kit.Tokens.accent : ThemeInk.hairline
                            CardLine { anchors.centerIn: parent; unit: sideNav.host.px; boardLine: true; text: sideNav.host.ui.newBtn ?? ""; size: 12; color: Kit.Tokens.text }
                            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: sideNav.host.settings.bindingNewProfile() }
                        }
                        Rectangle {
                            objectName: "ctrlMakeDefaultBtn"
                            width: (parent.width - 12 * sideNav.host.px) / 3
                            height: 30 * sideNav.host.px
                            radius: 10 * sideNav.host.px
                            color: ThemeInk.rowSurface
                            border.width: 1 * sideNav.host.px
                            border.color: ThemeInk.hairline
                            CardLine { anchors.centerIn: parent; unit: sideNav.host.px; boardLine: true; text: sideNav.host.ui.defaultBtn ?? ""; size: 12; color: Kit.Tokens.text }
                            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: sideNav.host.settings.bindingMakeDefaultProfile() }
                        }
                        Rectangle {
                            objectName: "ctrlDelProfileBtn"
                            width: (parent.width - 12 * sideNav.host.px) / 3
                            height: 30 * sideNav.host.px
                            radius: 10 * sideNav.host.px
                            color: ThemeInk.rowSurface
                            border.width: 1 * sideNav.host.px
                            border.color: ThemeInk.hairline
                            CardLine { anchors.centerIn: parent; unit: sideNav.host.px; boardLine: true; text: sideNav.host.ui.delBtn ?? ""; size: 12; color: ThemeInk.error }
                            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: sideNav.host.settings.bindingDeleteProfile() }
                        }
                    }
                }

                // Player Seat Selector (supports 1..4+ without min(2) clamp).
                Column {
                    visible: !sideNav.host.keysMode
                    width: parent.width
                    spacing: 6 * sideNav.host.px
                    CardLine { unit: sideNav.host.px; boardLine: true; text: sideNav.host.ui.seatHeading ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.dim }
                    Flow {
                        id: sidePlayerFlow
                        width: parent.width
                        spacing: 6 * sideNav.host.px
                        Repeater {
                            model: sideNav.host.playersList
                            Rectangle {
                                id: pBtn
                                required property int index
                                required property var modelData
                                objectName: "ctrlPlayer." + pBtn.index
                                width: 56 * sideNav.host.px
                                height: 34 * sideNav.host.px
                                radius: 10 * sideNav.host.px
                                color: pBtn.modelData.active === true ? Kit.Tokens.accent : ThemeInk.rowSurface
                                border.width: pBtn.modelData.focused === true ? 2 * sideNav.host.px : (pBtn.modelData.active === true ? 0 : 1 * sideNav.host.px)
                                border.color: pBtn.modelData.focused === true ? (pBtn.modelData.active === true ? Kit.Tokens.text : Kit.Tokens.accent) : ThemeInk.hairline
                                CardLine {
                                    anchors.centerIn: parent
                                    unit: sideNav.host.px
                                    boardLine: true
                                    text: pBtn.modelData.short ?? ""
                                    size: 13
                                    weight: Font.Bold
                                    color: pBtn.modelData.active === true ? Kit.Tokens.overAccent : Kit.Tokens.text
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: sideNav.host.settings.bindingPlayer(pBtn.modelData.player ?? 1)
                                }
                            }
                        }
                    }
                }

                Rectangle { width: parent.width; height: 1 * sideNav.host.px; color: ThemeInk.hairline }

                CardLine { unit: sideNav.host.px; boardLine: true; text: sideNav.host.ui.allConsolesHeading ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.dim }
                Column {
                    id: consoleListCol
                    width: parent.width
                    spacing: 4 * sideNav.host.px
                    Repeater {
                        model: sideNav.host.allConsoles
                        Rectangle {
                            id: cBtn
                            required property int index
                            required property var modelData
                            objectName: "ctrlConsole." + cBtn.index
                            width: parent.width
                            height: 36 * sideNav.host.px
                            radius: 10 * sideNav.host.px
                            color: (cBtn.modelData.active === true || cBtn.modelData.focused === true) ? Kit.Tokens.surfaceRaised : "transparent"
                            border.width: cBtn.modelData.focused === true ? 2 * sideNav.host.px : (cBtn.modelData.active === true ? 1 * sideNav.host.px : 0)
                            border.color: Kit.Tokens.accent
                            Row {
                                anchors.fill: parent
                                anchors.leftMargin: 10 * sideNav.host.px
                                anchors.rightMargin: 10 * sideNav.host.px
                                spacing: 8 * sideNav.host.px
                                CardPlanet {
                                    anchors.verticalCenter: parent.verticalCenter
                                    unit: sideNav.host.px
                                    planet: cBtn.modelData.planet ?? 0
                                    side: 18
                                }
                                CardLine {
                                    width: parent.width - 54 * sideNav.host.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    elide: Text.ElideRight
                                    unit: sideNav.host.px
                                    boardLine: true
                                    text: cBtn.modelData.name ?? ""
                                    size: 13
                                    weight: cBtn.modelData.active === true ? Font.Bold : Font.Normal
                                    color: cBtn.modelData.active === true ? Kit.Tokens.text : Kit.Tokens.muted
                                }
                                CardLine {
                                    anchors.verticalCenter: parent.verticalCenter
                                    unit: sideNav.host.px
                                    boardLine: true
                                    text: "" + (cBtn.modelData.count ?? 0)
                                    size: 11
                                    color: ThemeInk.dim
                                }
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: sideNav.host.settings.bindingConsole(cBtn.modelData.key ?? "")
                            }
                        }
                    }
                }
            }
        }
    }
}
