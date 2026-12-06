pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.App

// Controllers sub-views 0 (Players & Seats 1-8) and 2 (Global Hotkeys & Guide Chords).
Item {
    id: subViews
    required property var host

    // Sub-view 0: Players & Seats (1-8).
    Rectangle {
        objectName: "ctrlPlayersView"
        visible: subViews.host.subIndex === 0
        anchors.fill: parent
        radius: 20 * subViews.host.px
        color: ThemeInk.glass
        border.width: 1 * subViews.host.px
        border.color: ThemeInk.hairline

        Column {
            anchors.fill: parent
            anchors.margins: 24 * subViews.host.px
            spacing: 18 * subViews.host.px

            Item {
                width: parent.width
                height: 54 * subViews.host.px
                Column {
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 4 * subViews.host.px
                    CardLine { unit: subViews.host.px; boardLine: true; text: subViews.host.ui.playersTitle ?? ""; size: 26; weight: Font.Bold; color: Kit.Tokens.text }
                    CardLine { unit: subViews.host.px; boardLine: true; text: subViews.host.ui.playersSubtitle ?? ""; size: 14; color: ThemeInk.dim }
                }
                Rectangle {
                    objectName: "ctrlToggle8Seats"
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    width: s8Lbl.implicitWidth + 28 * subViews.host.px
                    height: 38 * subViews.host.px
                    radius: 19 * subViews.host.px
                    color: ThemeInk.rowSurface
                    border.width: 1 * subViews.host.px
                    border.color: Kit.Tokens.accent
                    CardLine {
                        id: s8Lbl; anchors.centerIn: parent; unit: subViews.host.px; boardLine: true
                        text: subViews.host.board.showAllSeats === true ? (subViews.host.ui.seatsShow4 ?? "") : (subViews.host.ui.seatsShow8 ?? "")
                        size: 14; weight: Font.DemiBold; color: Kit.Tokens.text
                    }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: subViews.host.settings.bindingToggleAllSeats() }
                }
            }

            // Keyboard Player Assignment Bar.
            Rectangle {
                width: parent.width
                height: 54 * subViews.host.px
                radius: 14 * subViews.host.px
                color: ThemeInk.rowSurface
                border.width: 1 * subViews.host.px
                border.color: ThemeInk.hairline

                Row {
                    anchors.left: parent.left; anchors.leftMargin: 16 * subViews.host.px; anchors.verticalCenter: parent.verticalCenter
                    spacing: 12 * subViews.host.px
                    CardLine { anchors.verticalCenter: parent.verticalCenter; unit: subViews.host.px; boardLine: true; text: subViews.host.ui.kbAssignLabel ?? ""; size: 15; weight: Font.DemiBold; color: Kit.Tokens.text }
                }
                Row {
                    anchors.right: parent.right; anchors.rightMargin: 16 * subViews.host.px; anchors.verticalCenter: parent.verticalCenter
                    spacing: 8 * subViews.host.px
                    Repeater {
                        model: subViews.host.kbSeatsList
                        Rectangle {
                            id: kbP
                            required property int index
                            required property var modelData
                            objectName: "ctrlKbSeat." + kbP.index
                            width: 52 * subViews.host.px; height: 32 * subViews.host.px; radius: 16 * subViews.host.px
                            color: kbP.modelData.active === true ? Kit.Tokens.accent : Kit.Tokens.surfaceRaised
                            CardLine {
                                anchors.centerIn: parent; unit: subViews.host.px; boardLine: true; text: kbP.modelData.label ?? ""
                                size: 13; weight: Font.Bold; color: kbP.modelData.active === true ? Kit.Tokens.overAccent : Kit.Tokens.text
                            }
                            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: subViews.host.settings.bindingStepKeyboardPlayer((kbP.modelData.seat ?? 1) - (subViews.host.board.keyboardPlayer ?? 1)) }
                        }
                    }
                }
            }

            // 2-Column Player Seat Cards Grid.
            Flickable {
                width: parent.width
                height: parent.height - 150 * subViews.host.px
                contentHeight: seatsGrid.height
                clip: true

                Grid {
                    id: seatsGrid
                    width: parent.width
                    columns: 2
                    columnSpacing: 14 * subViews.host.px
                    rowSpacing: 14 * subViews.host.px

                    Repeater {
                        model: subViews.host.seatsList
                        Rectangle {
                            id: sCard
                            required property int index
                            required property var modelData
                            objectName: "ctrlSeatCard." + sCard.index
                            width: (seatsGrid.width - 14 * subViews.host.px) / 2
                            height: 112 * subViews.host.px
                            radius: 16 * subViews.host.px
                            color: sCard.modelData.focused === true ? Kit.Tokens.surfaceRaised : ThemeInk.rowSurface
                            border.width: (sCard.modelData.focused === true || sCard.modelData.pressed === true) ? 2 * subViews.host.px : 1 * subViews.host.px
                            border.color: (sCard.modelData.focused === true || sCard.modelData.pressed === true) ? Kit.Tokens.accent : ThemeInk.hairline

                            Column {
                                anchors.fill: parent
                                anchors.margins: 14 * subViews.host.px
                                spacing: 6 * subViews.host.px

                                Row {
                                    width: parent.width
                                    spacing: 10 * subViews.host.px
                                    CardLine { unit: subViews.host.px; boardLine: true; text: sCard.modelData.seatTitle ?? ""; size: 17; weight: Font.Bold; color: Kit.Tokens.text }
                                    CardLine {
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: subViews.host.px; boardLine: true
                                        text: sCard.modelData.statusLabel ?? ""
                                        size: 12; weight: Font.Bold
                                        color: sCard.modelData.connected === true ? ThemeInk.success : (sCard.modelData.reserved === true ? ThemeInk.attention : Kit.Tokens.muted)
                                    }
                                }
                                CardLine {
                                    width: parent.width; elide: Text.ElideRight; unit: subViews.host.px; boardLine: true
                                    text: sCard.modelData.deviceName ?? ""; size: 14; color: ThemeInk.dim
                                }
                                Row {
                                    spacing: 8 * subViews.host.px
                                    Rectangle {
                                        visible: sCard.modelData.connected === true && (sCard.modelData.seat ?? 1) > 1
                                        width: swLbl.implicitWidth + 18 * subViews.host.px; height: 26 * subViews.host.px; radius: 13 * subViews.host.px
                                        color: Kit.Tokens.surfaceRaised; border.width: 1 * subViews.host.px; border.color: ThemeInk.hairline
                                        CardLine { id: swLbl; anchors.centerIn: parent; unit: subViews.host.px; boardLine: true; text: subViews.host.ui.swapP1 ?? ""; size: 11; color: Kit.Tokens.text }
                                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: subViews.host.settings.bindingSwapSeat(sCard.modelData.seat ?? 2) }
                                    }
                                    Rectangle {
                                        visible: sCard.modelData.reserved === true
                                        width: fgLbl.implicitWidth + 18 * subViews.host.px; height: 26 * subViews.host.px; radius: 13 * subViews.host.px
                                        color: ThemeInk.errorFill; border.width: 1 * subViews.host.px; border.color: ThemeInk.error
                                        CardLine { id: fgLbl; anchors.centerIn: parent; unit: subViews.host.px; boardLine: true; text: subViews.host.ui.forgetSeat ?? ""; size: 11; color: ThemeInk.error }
                                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: subViews.host.settings.bindingForgetSeat(sCard.modelData.seat ?? 1) }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Sub-view 2: Global Hotkeys & Guide Chords.
    Rectangle {
        objectName: "ctrlHotkeysView"
        visible: subViews.host.subIndex === 2
        anchors.fill: parent
        radius: 20 * subViews.host.px
        color: ThemeInk.glass
        border.width: 1 * subViews.host.px
        border.color: ThemeInk.hairline

        Column {
            anchors.fill: parent
            anchors.margins: 24 * subViews.host.px
            spacing: 16 * subViews.host.px

            Item {
                width: parent.width
                height: 54 * subViews.host.px
                Column {
                    anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter; spacing: 4 * subViews.host.px
                    CardLine { unit: subViews.host.px; boardLine: true; text: subViews.host.ui.hotkeysTitle ?? ""; size: 26; weight: Font.Bold; color: Kit.Tokens.text }
                    CardLine { unit: subViews.host.px; boardLine: true; text: subViews.host.ui.hotkeysSubtitle ?? ""; size: 14; color: ThemeInk.dim }
                }
                Row {
                    anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; spacing: 10 * subViews.host.px
                    Rectangle {
                        objectName: "ctrlGuideChordsToggle"
                        width: gcWords.implicitWidth + 24 * subViews.host.px; height: 38 * subViews.host.px; radius: 19 * subViews.host.px
                        color: ThemeInk.rowSurface; border.width: 1 * subViews.host.px; border.color: ThemeInk.hairline
                        CardLine { id: gcWords; anchors.centerIn: parent; unit: subViews.host.px; boardLine: true; text: subViews.host.ui.guideChordsPill ?? ""; size: 14; weight: Font.DemiBold; color: Kit.Tokens.text }
                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: subViews.host.settings.bindingCycleHotkeyChord(subViews.host.ui.guideModeKey ?? "") }
                    }
                    Rectangle {
                        objectName: "ctrlResetHotkeysBtn"
                        width: rhWords.implicitWidth + 24 * subViews.host.px; height: 38 * subViews.host.px; radius: 19 * subViews.host.px
                        color: ThemeInk.errorFill; border.width: 1 * subViews.host.px; border.color: ThemeInk.error
                        CardLine { id: rhWords; anchors.centerIn: parent; unit: subViews.host.px; boardLine: true; text: subViews.host.ui.resetHotkeys ?? ""; size: 14; weight: Font.DemiBold; color: ThemeInk.error }
                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: subViews.host.settings.bindingResetHotkeys() }
                    }
                }
            }

            // Column headers.
            Row {
                width: parent.width
                CardLine { width: parent.width * 0.42; unit: subViews.host.px; boardLine: true; text: subViews.host.ui.hkColAction ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.dim }
                CardLine { width: parent.width * 0.26; unit: subViews.host.px; boardLine: true; text: subViews.host.ui.hkColKey ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.dim }
                CardLine { width: parent.width * 0.32; unit: subViews.host.px; boardLine: true; text: subViews.host.ui.hkColChord ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.dim }
            }

            Flickable {
                width: parent.width
                height: parent.height - 110 * subViews.host.px
                contentHeight: hkCol.height
                clip: true

                Column {
                    id: hkCol
                    width: parent.width
                    spacing: 8 * subViews.host.px

                    Repeater {
                        model: subViews.host.hotkeysList
                        Rectangle {
                            id: hkRow
                            required property int index
                            required property var modelData
                            objectName: "ctrlHotkeyRow." + hkRow.index
                            width: parent.width
                            height: 58 * subViews.host.px
                            radius: 14 * subViews.host.px
                            color: (hkRow.modelData.listening === true || hkRow.modelData.focused === true) ? Kit.Tokens.surfaceRaised : ThemeInk.rowSurface
                            border.width: (hkRow.modelData.listening === true || hkRow.modelData.focused === true) ? 2 * subViews.host.px : 1 * subViews.host.px
                            border.color: (hkRow.modelData.listening === true || hkRow.modelData.focused === true) ? Kit.Tokens.accent : ThemeInk.hairline

                            Row {
                                anchors.fill: parent
                                anchors.leftMargin: 16 * subViews.host.px
                                anchors.rightMargin: 16 * subViews.host.px

                                Column {
                                    width: parent.width * 0.42
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 3 * subViews.host.px
                                    Row {
                                        spacing: 8 * subViews.host.px
                                        CardLine { unit: subViews.host.px; boardLine: true; text: hkRow.modelData.label ?? ""; size: 16; weight: Font.DemiBold; color: Kit.Tokens.text }
                                        CardLine { anchors.verticalCenter: parent.verticalCenter; unit: subViews.host.px; boardLine: true; text: hkRow.modelData.mode ?? ""; size: 11; color: ThemeInk.dim }
                                    }
                                    CardLine {
                                        visible: hkRow.modelData.clash === true
                                        unit: subViews.host.px; boardLine: true; text: subViews.host.ui.hkClashWarn ?? ""; size: 12; color: ThemeInk.attention
                                    }
                                }

                                Item {
                                    width: parent.width * 0.26
                                    height: parent.height
                                    Rectangle {
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: hkKeyLbl.implicitWidth + 24 * subViews.host.px; height: 34 * subViews.host.px; radius: 10 * subViews.host.px
                                        color: hkRow.modelData.listening === true ? Kit.Tokens.accent : Kit.Tokens.surfaceRaised
                                        border.width: 1 * subViews.host.px; border.color: ThemeInk.hairline
                                        CardLine {
                                            id: hkKeyLbl; anchors.centerIn: parent; unit: subViews.host.px; boardLine: true
                                            text: hkRow.modelData.listening === true ? (subViews.host.ui.listeningDots ?? "") : (hkRow.modelData.key ?? "")
                                            size: 14; weight: Font.Bold; family: Kit.Tokens.faceCode
                                            color: hkRow.modelData.listening === true ? Kit.Tokens.overAccent : Kit.Tokens.text
                                        }
                                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: subViews.host.settings.bindingListenHotkey(hkRow.modelData.id ?? "") }
                                    }
                                }

                                Item {
                                    width: parent.width * 0.32
                                    height: parent.height
                                    Rectangle {
                                        objectName: "ctrlHotkeyChord." + hkRow.index
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: hkChordLbl.implicitWidth + 24 * subViews.host.px; height: 34 * subViews.host.px; radius: 10 * subViews.host.px
                                        color: Kit.Tokens.surfaceRaised
                                        border.width: 1 * subViews.host.px; border.color: ThemeInk.hairline
                                        CardLine {
                                            id: hkChordLbl; anchors.centerIn: parent; unit: subViews.host.px; boardLine: true
                                            text: hkRow.modelData.chord ?? ""
                                            size: 13; weight: Font.DemiBold; color: Kit.Tokens.accent
                                        }
                                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: subViews.host.settings.bindingCycleHotkeyChord(hkRow.modelData.id ?? "") }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
