pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import EmuSen.Kit as Kit
import EmuSen.App

// Collapsible left Constellation & Consoles rail for Reference Desktop Library.
Rectangle {
    id: sidebar
    objectName: "desktopLibrarySidebar"
    required property var host

    color: ThemeInk.glass
    border.width: 1
    border.color: ThemeInk.hairline

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Math.round(14 * sidebar.host.px)
        spacing: Math.round(10 * sidebar.host.px)

        Text {
            text: sidebar.host.chrome.constellationHeading ?? ""
            color: ThemeInk.muted
            font.family: Kit.Tokens.faceInterface
            font.pixelSize: Math.max(10, Math.round(11 * sidebar.host.px))
            font.weight: Kit.Tokens.weightWordmark
            font.letterSpacing: 1.1
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: Math.round(3 * sidebar.host.px)

            Repeater {
                model: sidebar.host.consoles.places ?? []
                delegate: Rectangle {
                    id: placeBtn
                    required property var modelData
                    readonly property bool current: sidebar.host.model.consoleKey === (placeBtn.modelData.key ?? "")
                    Layout.fillWidth: true
                    height: Math.round(32 * sidebar.host.px)
                    radius: Math.round(7 * sidebar.host.px)
                    color: placeBtn.current ? ThemeInk.glowWeak : placeHover.hovered ? ThemeInk.surfaceRaised : "transparent"
                    border.width: placeBtn.current ? 1 : 0
                    border.color: ThemeInk.coronaSoft

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: Math.round(10 * sidebar.host.px)
                        anchors.rightMargin: Math.round(10 * sidebar.host.px)
                        spacing: Math.round(8 * sidebar.host.px)

                        Text {
                            Layout.fillWidth: true
                            text: placeBtn.modelData.label ?? ""
                            elide: Text.ElideRight
                            color: placeBtn.current ? ThemeInk.textStrong : ThemeInk.text
                            font.family: Kit.Tokens.faceInterface
                            font.pixelSize: Math.max(11, Math.round(13 * sidebar.host.px))
                            font.weight: placeBtn.current ? Kit.Tokens.weightTitle : Kit.Tokens.weightSentence
                        }

                        Text {
                            text: String(placeBtn.modelData.count ?? 0)
                            color: placeBtn.current ? ThemeInk.textStrong : ThemeInk.muted
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(11 * sidebar.host.px))
                        }
                    }

                    HoverHandler {
                        id: placeHover
                    }

                    TapHandler {
                        onTapped: sidebar.host.model.selectConsole(placeBtn.modelData.key ?? "")
                    }
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 1
            color: ThemeInk.hairline
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: Math.round(6 * sidebar.host.px)

            Text {
                Layout.fillWidth: true
                text: sidebar.host.chrome.consolesHeading ?? ""
                color: ThemeInk.muted
                font.family: Kit.Tokens.faceInterface
                font.pixelSize: Math.max(10, Math.round(11 * sidebar.host.px))
                font.weight: Kit.Tokens.weightWordmark
                font.letterSpacing: 1.1
            }

            Text {
                text: sidebar.host.consoles.countsLine ?? ""
                color: ThemeInk.dim
                font.family: Kit.Tokens.faceCode
                font.pixelSize: Math.max(10, Math.round(11 * sidebar.host.px))
            }
        }

        // Scope pills: Active vs All.
        RowLayout {
            Layout.fillWidth: true
            spacing: Math.round(6 * sidebar.host.px)

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: Math.round(26 * sidebar.host.px)
                radius: Math.round(6 * sidebar.host.px)
                color: sidebar.host.model.consoleScope === 1 ? ThemeInk.surfaceRaised : "transparent"
                border.width: 1
                border.color: sidebar.host.model.consoleScope === 1 ? ThemeInk.coronaSoft : ThemeInk.hairline

                Text {
                    anchors.centerIn: parent
                    text: sidebar.host.chrome.scopeActive ?? ""
                    color: sidebar.host.model.consoleScope === 1 ? ThemeInk.textStrong : ThemeInk.muted
                    font.family: Kit.Tokens.faceInterface
                    font.pixelSize: Math.max(10, Math.round(11 * sidebar.host.px))
                    font.weight: Kit.Tokens.weightTitle
                }

                TapHandler {
                    onTapped: sidebar.host.model.consoleScope = 1
                }
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: Math.round(26 * sidebar.host.px)
                radius: Math.round(6 * sidebar.host.px)
                color: sidebar.host.model.consoleScope === 0 ? ThemeInk.surfaceRaised : "transparent"
                border.width: 1
                border.color: sidebar.host.model.consoleScope === 0 ? ThemeInk.coronaSoft : ThemeInk.hairline

                Text {
                    anchors.centerIn: parent
                    text: sidebar.host.chrome.scopeAll ?? ""
                    color: sidebar.host.model.consoleScope === 0 ? ThemeInk.textStrong : ThemeInk.muted
                    font.family: Kit.Tokens.faceInterface
                    font.pixelSize: Math.max(10, Math.round(11 * sidebar.host.px))
                    font.weight: Kit.Tokens.weightTitle
                }

                TapHandler {
                    onTapped: sidebar.host.model.consoleScope = 0
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: Math.round(30 * sidebar.host.px)
            radius: Math.round(7 * sidebar.host.px)
            color: ThemeInk.inputSurface
            border.width: 1
            border.color: consoleFilterInput.activeFocus ? ThemeInk.corona : ThemeInk.hairline

            TextField {
                id: consoleFilterInput
                objectName: "desktopConsoleFilterInput"
                anchors.fill: parent
                leftPadding: Math.round(10 * sidebar.host.px)
                rightPadding: Math.round(10 * sidebar.host.px)
                color: ThemeInk.textStrong
                placeholderTextColor: ThemeInk.dim
                placeholderText: sidebar.host.chrome.consoleFilterPlaceholder ?? ""
                font.family: Kit.Tokens.faceInterface
                font.pixelSize: Math.max(11, Math.round(12 * sidebar.host.px))
                text: sidebar.host.model.consoleFilter
                background: Item {}
                signal syncModelText()
                onSyncModelText: if (text !== sidebar.host.model.consoleFilter) text = sidebar.host.model.consoleFilter
                onTextChanged: if (text !== sidebar.host.model.consoleFilter) sidebar.host.model.consoleFilter = text
                Connections {
                    target: sidebar.host.model
                    function onConsoleFilterChanged() { consoleFilterInput.syncModelText() }
                }
            }
        }

        ListView {
            id: consoleList
            objectName: "desktopConsoleList"
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: Math.round(3 * sidebar.host.px)
            model: sidebar.host.consoles.consoles ?? []
            ScrollBar.vertical: ScrollBar {
                policy: ScrollBar.AsNeeded
            }

            delegate: Rectangle {
                id: conRow
                required property var modelData
                readonly property bool current: sidebar.host.model.consoleKey === (conRow.modelData.key ?? "")
                width: consoleList.width
                height: Math.round(32 * sidebar.host.px)
                radius: Math.round(7 * sidebar.host.px)
                color: conRow.current ? ThemeInk.glowWeak : conHover.hovered ? ThemeInk.surfaceRaised : "transparent"
                border.width: conRow.current ? 1 : 0
                border.color: ThemeInk.coronaSoft

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: Math.round(8 * sidebar.host.px)
                    anchors.rightMargin: Math.round(10 * sidebar.host.px)
                    spacing: Math.round(8 * sidebar.host.px)

                    CardPlanet {
                        unit: sidebar.host.px
                        side: 16
                        glowBlur: 6
                        glowSpread: 1
                        planet: conRow.modelData.planet ?? -2
                    }

                    Text {
                        Layout.fillWidth: true
                        text: conRow.modelData.name ?? ""
                        elide: Text.ElideRight
                        color: conRow.current ? ThemeInk.textStrong : ThemeInk.text
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(11, Math.round(12 * sidebar.host.px))
                        font.weight: conRow.current ? Kit.Tokens.weightTitle : Kit.Tokens.weightSentence
                    }

                    Text {
                        text: String(conRow.modelData.count ?? 0)
                        color: conRow.current ? ThemeInk.textStrong : ThemeInk.dim
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(10, Math.round(11 * sidebar.host.px))
                    }
                }

                HoverHandler {
                    id: conHover
                }

                TapHandler {
                    onTapped: sidebar.host.model.selectConsole(conRow.modelData.key ?? "")
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: Math.round(34 * sidebar.host.px)
            radius: Math.round(8 * sidebar.host.px)
            color: ThemeInk.surfaceRaised
            border.width: 1
            border.color: ThemeInk.hairline

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: Math.round(10 * sidebar.host.px)
                anchors.rightMargin: Math.round(10 * sidebar.host.px)
                spacing: Math.round(8 * sidebar.host.px)

                Rectangle {
                    Layout.preferredWidth: Math.round(8 * sidebar.host.px)
                    Layout.preferredHeight: Layout.preferredWidth
                    radius: width / 2
                    color: sidebar.host.model.controllers > 0 ? ThemeInk.success : ThemeInk.muted
                }

                Text {
                    Layout.fillWidth: true
                    text: sidebar.host.consoles.controllersLine ?? ""
                    elide: Text.ElideRight
                    color: ThemeInk.text
                    font.family: Kit.Tokens.faceInterface
                    font.pixelSize: Math.max(10, Math.round(11 * sidebar.host.px))
                }
            }
        }
    }
}
