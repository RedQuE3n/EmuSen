pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit

// Browse .cht file overlay modal with header, workbench body, and docked keyboard.
Item {
    id: overlay
    objectName: "cheatsBrowseOverlay"
    required property var host
    required property var browseModel

    readonly property bool browseOpen: overlay.host.browseOpen
    readonly property bool browseTyping: overlay.host.browseTyping
    onBrowseOpenChanged: {
        if (overlay.browseOpen) {
            browseSearchInput.text = overlay.host.view?.browseQuery ?? ""
            browseSearchTypist.setText(browseSearchInput.text, browseSearchInput.text.length)
            if (!overlay.browseTyping) {
                browseSearchInput.focus = false
                overlay.host.navScope.forceActiveFocus()
            }
        } else {
            browseSearchInput.focus = false
        }
    }
    onBrowseTypingChanged: {
        browseSearchTypist.setText(browseSearchInput.text, browseSearchInput.text.length)
        if (overlay.browseOpen && overlay.browseTyping) browseKeyboard.forceActiveFocus()
        else browseSearchInput.focus = false
    }

    visible: host.browseOpen
    anchors.fill: parent
    z: 10

    component BrowseModeTab: CheatsEclipsePillButton {
        id: modeTab
        property bool activeTab: false
        host: overlay.host
        fixedWidth: (parent.width - 4 * overlay.host.unit) / 2
        pillHeight: parent.height
        pillRadius: 16 * overlay.host.unit
        fillColor: modeTab.activeTab ? Kit.Tokens.accent : overlay.host.transparentColor
        borderWidth: modeTab.focused ? 1.5 * overlay.host.unit : 0
        borderColor: overlay.host.coronaColor
        ringGap: 2 * overlay.host.unit
        ringBlur: 18 * overlay.host.unit
        ringSpread: 3 * overlay.host.unit
        textWeight: modeTab.activeTab ? Font.DemiBold : Font.Normal
        textColor: modeTab.activeTab ? Kit.Tokens.overAccent : overlay.host.inkColor
    }

    Kit.KeyboardModel {
        id: browseSearchTypist
        onTextChanged: {
            if (overlay.host.browseTyping && browseSearchInput.text !== browseSearchTypist.text) {
                browseSearchInput.text = browseSearchTypist.text
                overlay.host.tool.eclipseActCode(16, browseSearchTypist.text)
            }
        }
        onClosed: overlay.host.tool.eclipseActCode(11, "")
    }

    Rectangle {
        anchors.fill: parent
        color: Qt.alpha(overlay.host.groundColor, 0.88)
        MouseArea { anchors.fill: parent }
    }

    Rectangle {
        anchors.centerIn: parent
        width: 1560 * overlay.host.unit
        height: 920 * overlay.host.unit
        radius: 24 * overlay.host.unit
        color: overlay.host.cardColor
        border.width: 1 * overlay.host.unit
        border.color: overlay.host.outlineColor

        Column {
            x: 28 * overlay.host.unit
            y: 24 * overlay.host.unit
            width: parent.width - 56 * overlay.host.unit
            height: parent.height - 48 * overlay.host.unit
            spacing: 16 * overlay.host.unit

            // Browse top header: title, Library Matches / Full Database toggle, search field, and close button.
            Item {
                width: parent.width
                height: 52 * overlay.host.unit

                Column {
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 3 * overlay.host.unit
                    CardLine {
                        unit: overlay.host.unit
                        boardLine: true
                        text: overlay.host.view?.browseTitle ?? ""
                        size: 24
                        weight: Font.DemiBold
                        color: overlay.host.inkColor
                    }
                    CardLine {
                        unit: overlay.host.unit
                        boardLine: true
                        text: overlay.host.view?.browseHeaderSub ?? ""
                        size: 14
                        color: overlay.host.mutedColor
                    }
                }

                Row {
                    anchors.right: browseCloseWrap.left
                    anchors.rightMargin: 14 * overlay.host.unit
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 12 * overlay.host.unit

                    Rectangle {
                        width: 320 * overlay.host.unit
                        height: 40 * overlay.host.unit
                        radius: 20 * overlay.host.unit
                        color: overlay.host.groundColor
                        border.width: 1 * overlay.host.unit
                        border.color: overlay.host.outlineColor
                        Row {
                            anchors.fill: parent
                            anchors.margins: 4 * overlay.host.unit
                            spacing: 4 * overlay.host.unit

                            BrowseModeTab {
                                objectName: "browseModeMatched"
                                activeTab: overlay.host.view?.browseMatchedOnly === true
                                focused: overlay.host.browseZone === 2 && overlay.host.browseModeCursor === 0
                                label: overlay.host.view?.browseModeMatchedLabel ?? ""
                                onActivated: overlay.host.tool.eclipseActCode(23, "")
                            }

                            BrowseModeTab {
                                objectName: "browseModeAll"
                                activeTab: !(overlay.host.view?.browseMatchedOnly === true)
                                focused: overlay.host.browseZone === 2 && overlay.host.browseModeCursor === 1
                                label: overlay.host.view?.browseModeAllLabel ?? ""
                                onActivated: overlay.host.tool.eclipseActCode(24, "")
                            }
                        }
                    }

                    Rectangle {
                        objectName: "browseSearchBox"
                        width: 310 * overlay.host.unit
                        height: 40 * overlay.host.unit
                        radius: 20 * overlay.host.unit
                        color: overlay.host.groundColor
                        border.width: (browseSearchInput.activeFocus || overlay.host.browseZone === 3) ? 1.5 * overlay.host.unit : 1 * overlay.host.unit
                        border.color: (browseSearchInput.activeFocus || overlay.host.browseZone === 3) ? overlay.host.coronaColor : overlay.host.outlineColor
                        Kit.FocusRing {
                            anchors.fill: parent
                            visible: overlay.host.browseZone === 3 && !overlay.host.browseTyping
                            radius: 20 * overlay.host.unit
                            gap: 2 * overlay.host.unit
                            thickness: 2 * overlay.host.unit
                            glowColor: Kit.Tokens.glowColor
                            glowBlur: 20 * overlay.host.unit
                            glowSpread: 3 * overlay.host.unit
                            pixelScale: overlay.host.pixelScale
                        }
                        TextInput {
                            id: browseSearchInput
                            objectName: "browseSearchInput"
                            anchors.fill: parent
                            anchors.leftMargin: 16 * overlay.host.unit
                            anchors.rightMargin: 16 * overlay.host.unit
                            verticalAlignment: TextInput.AlignVCenter
                            color: overlay.host.inkColor
                            font.family: Kit.Tokens.faceText
                            font.pixelSize: 15 * overlay.host.unit
                            clip: true
                            onTextEdited: overlay.host.tool.eclipseActCode(16, browseSearchInput.text)
                            Keys.onPressed: (event) => {
                                if (event.key === Qt.Key_Escape || event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                                    browseSearchInput.focus = false
                                    overlay.host.navScope.forceActiveFocus()
                                    event.accepted = true
                                } else if (event.key === Qt.Key_Down) {
                                    browseSearchInput.focus = false
                                    overlay.host.navScope.forceActiveFocus()
                                    overlay.host.tool.eclipseNav(1)
                                    event.accepted = true
                                }
                            }
                        }
                        CardLine {
                            visible: browseSearchInput.text.length === 0
                            anchors.left: parent.left
                            anchors.leftMargin: 16 * overlay.host.unit
                            anchors.verticalCenter: parent.verticalCenter
                            unit: overlay.host.unit
                            boardLine: true
                            text: overlay.host.view?.browseSearchPlaceholder ?? ""
                            size: 15
                            color: overlay.host.mutedColor
                        }
                    }
                }

                Rectangle {
                    id: browseCloseWrap
                    objectName: "browseCloseButton"
                    anchors.right: parent.right
                    y: (parent.height - height) / 2
                    width: 40 * overlay.host.unit
                    height: 40 * overlay.host.unit
                    radius: 20 * overlay.host.unit
                    color: overlay.host.raisedColor
                    border.width: overlay.host.browseZone === 9 ? 2 * overlay.host.unit : 1 * overlay.host.unit
                    border.color: overlay.host.browseZone === 9 ? overlay.host.coronaColor : overlay.host.outlineColor
                    Kit.FocusRing {
                        anchors.fill: parent
                        visible: overlay.host.browseZone === 9
                        radius: 20 * overlay.host.unit
                        gap: 2 * overlay.host.unit
                        thickness: 2 * overlay.host.unit
                        glowColor: Kit.Tokens.glowColor
                        glowBlur: 20 * overlay.host.unit
                        glowSpread: 3 * overlay.host.unit
                        pixelScale: overlay.host.pixelScale
                    }
                    CardGlyph {
                        anchors.centerIn: parent
                        unit: overlay.host.unit
                        button: Kit.Pad.Back
                        family: overlay.host.padFamily
                        side: 22
                        letterSize: 13
                        ink: overlay.host.inkColor
                        ring: overlay.host.outlineColor
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: overlay.host.tool.eclipseActCode(10, "")
                    }
                }
            }

            CheatsEclipseBrowseBody {
                id: browseBody
                host: overlay.host
                browseModel: overlay.browseModel
                width: parent.width
                height: parent.height - 68 * overlay.host.unit
            }
        }

        Rectangle {
            id: browseKeyboardDock
            visible: overlay.host.browseOpen && overlay.host.browseTyping
            x: 20 * overlay.host.unit
            y: parent.height - height - 20 * overlay.host.unit
            width: parent.width - 40 * overlay.host.unit
            height: browseKeyboard.height + 24 * overlay.host.unit
            radius: 18 * overlay.host.unit
            color: overlay.host.cardColor
            border.width: 1 * overlay.host.unit
            border.color: overlay.host.outlineColor

            EclipseKeyboard {
                id: browseKeyboard
                x: 12 * overlay.host.unit
                y: 12 * overlay.host.unit
                width: parent.width - 24 * overlay.host.unit
                unit: overlay.host.unit
                pixelScale: overlay.host.pixelScale
                typist: browseSearchTypist
                focus: overlay.host.browseOpen && overlay.host.browseTyping
                activeFocusOnKeys: overlay.host.browseOpen && overlay.host.browseTyping
                eraseIcon: overlay.host.view?.eraseIcon ?? ""
            }
        }
    }
}
