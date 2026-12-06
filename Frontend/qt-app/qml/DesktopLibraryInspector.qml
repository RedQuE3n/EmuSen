pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.App

// Collapsible right Game Inspector pane for Reference Desktop Library.
Rectangle {
    id: inspectorPane
    objectName: "desktopLibraryInspector"
    required property var host

    color: ThemeInk.glass
    border.width: 1
    border.color: ThemeInk.hairline

    Flickable {
        anchors.fill: parent
        anchors.margins: Math.round(16 * inspectorPane.host.px)
        contentHeight: inspectorCol.implicitHeight
        clip: true

        ColumnLayout {
            id: inspectorCol
            width: parent.width
            spacing: Math.round(12 * inspectorPane.host.px)

            RowLayout {
                Layout.fillWidth: true
                spacing: Math.round(8 * inspectorPane.host.px)

                Text {
                    Layout.fillWidth: true
                    text: inspectorPane.host.chrome.inspectorHeading ?? ""
                    color: ThemeInk.muted
                    font.family: Kit.Tokens.faceInterface
                    font.pixelSize: Math.max(10, Math.round(11 * inspectorPane.host.px))
                    font.weight: Kit.Tokens.weightWordmark
                    font.letterSpacing: 1.1
                }

                Rectangle {
                    Layout.preferredWidth: Math.round(28 * inspectorPane.host.px)
                    Layout.preferredHeight: Layout.preferredWidth
                    radius: width / 2
                    color: ThemeInk.surfaceRaised
                    border.width: 1
                    border.color: ThemeInk.hairline

                    Item {
                        anchors.centerIn: parent
                        width: Math.round(13 * inspectorPane.host.px)
                        height: width
                        Shape {
                            width: 24
                            height: 24
                            scale: parent.width / 24
                            transformOrigin: Item.TopLeft
                            preferredRendererType: Shape.CurveRenderer
                            ShapePath {
                                fillColor: (inspectorPane.host.inspector.favourite ?? false) ? ThemeInk.accent : "transparent"
                                strokeColor: (inspectorPane.host.inspector.favourite ?? false) ? ThemeInk.accent : ThemeInk.text
                                strokeWidth: 1.8
                                capStyle: ShapePath.RoundCap
                                joinStyle: ShapePath.RoundJoin
                                PathSvg { path: inspectorPane.host.chrome.icons?.heart ?? "" }
                            }
                        }
                    }

                    TapHandler {
                        onTapped: inspectorPane.host.model.toggleSelectedFavourite()
                    }
                }
            }

            // Hero banner preview.
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: Math.round(128 * inspectorPane.host.px)
                radius: Math.round(10 * inspectorPane.host.px)
                color: ThemeInk.surfaceRaised
                border.width: 1
                border.color: ThemeInk.hairline

                EclipseArtPlate {
                    anchors.fill: parent
                    anchors.margins: 1
                    unit: inspectorPane.host.px
                    radius: 9
                    cover: inspectorPane.host.inspector.heroUrl ?? ""
                    swatch: inspectorPane.host.inspector.swatch ?? null
                    slot: 0
                }
            }

            Text {
                Layout.fillWidth: true
                text: inspectorPane.host.inspector.subtitle ?? ""
                elide: Text.ElideRight
                color: ThemeInk.muted
                font.family: Kit.Tokens.faceCode
                font.pixelSize: Math.max(10, Math.round(11 * inspectorPane.host.px))
                font.letterSpacing: 0.6
            }

            Text {
                objectName: "desktopInspectorTitle"
                Layout.fillWidth: true
                text: inspectorPane.host.inspector.title ?? ""
                wrapMode: Text.WordWrap
                color: ThemeInk.textStrong
                font.family: Kit.Tokens.faceInterface
                font.pixelSize: Math.max(18, Math.round(22 * inspectorPane.host.px))
                font.weight: Kit.Tokens.weightTitle
            }

            // Play / Resume buttons.
            RowLayout {
                Layout.fillWidth: true
                spacing: Math.round(8 * inspectorPane.host.px)

                Rectangle {
                    objectName: "desktopPlayButton"
                    Layout.fillWidth: true
                    Layout.preferredHeight: Math.round(38 * inspectorPane.host.px)
                    radius: height / 2
                    color: Kit.Tokens.accent

                    Text {
                        anchors.centerIn: parent
                        text: inspectorPane.host.chrome.playLabel ?? ""
                        color: Kit.Tokens.overAccent
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(12, Math.round(13 * inspectorPane.host.px))
                        font.weight: Kit.Tokens.weightTitle
                    }

                    TapHandler {
                        onTapped: inspectorPane.host.model.launchRequested(inspectorPane.host.selectedPath)
                    }
                }

                Rectangle {
                    objectName: "desktopResumeButton"
                    visible: inspectorPane.host.inspector.running ?? false
                    Layout.fillWidth: true
                    Layout.preferredHeight: Math.round(38 * inspectorPane.host.px)
                    radius: height / 2
                    color: ThemeInk.surfaceRaised
                    border.width: 1
                    border.color: ThemeInk.corona

                    Text {
                        anchors.centerIn: parent
                        text: inspectorPane.host.chrome.resumeSlotLabel ?? ""
                        color: ThemeInk.textStrong
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(12, Math.round(13 * inspectorPane.host.px))
                        font.weight: Kit.Tokens.weightTitle
                    }

                    TapHandler {
                        onTapped: inspectorPane.host.model.resumeRequested()
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 1
                color: ThemeInk.hairline
            }

            Text {
                text: inspectorPane.host.inspector.statesHeading ?? (inspectorPane.host.chrome.saveStatesLabel ?? "")
                color: ThemeInk.muted
                font.family: Kit.Tokens.faceInterface
                font.pixelSize: Math.max(10, Math.round(11 * inspectorPane.host.px))
                font.weight: Kit.Tokens.weightWordmark
                font.letterSpacing: 1.0
            }

            Text {
                visible: (inspectorPane.host.inspector.statesCount ?? 0) === 0
                text: inspectorPane.host.chrome.noStatesLabel ?? ""
                color: ThemeInk.dim
                font.family: Kit.Tokens.faceInterface
                font.pixelSize: Math.max(11, Math.round(12 * inspectorPane.host.px))
            }

            ColumnLayout {
                visible: (inspectorPane.host.inspector.statesCount ?? 0) > 0
                Layout.fillWidth: true
                spacing: Math.round(6 * inspectorPane.host.px)

                Repeater {
                    model: inspectorPane.host.inspector.states ?? []
                    delegate: Rectangle {
                        id: stRow
                        required property var modelData
                        Layout.fillWidth: true
                        Layout.preferredHeight: Math.round(40 * inspectorPane.host.px)
                        radius: Math.round(7 * inspectorPane.host.px)
                        color: stHover.hovered ? ThemeInk.glowWeak : ThemeInk.surfaceRaised
                        border.width: 1
                        border.color: (stRow.modelData.isAuto ?? false) ? ThemeInk.accentSoft : ThemeInk.hairline

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: Math.round(8 * inspectorPane.host.px)
                            anchors.rightMargin: Math.round(10 * inspectorPane.host.px)
                            spacing: Math.round(8 * inspectorPane.host.px)

                            Rectangle {
                                visible: (stRow.modelData.pictureUrl ?? "").length > 0
                                Layout.preferredWidth: Math.round(36 * inspectorPane.host.px)
                                Layout.preferredHeight: Math.round(24 * inspectorPane.host.px)
                                radius: Math.round(4 * inspectorPane.host.px)
                                clip: true
                                color: ThemeInk.glass
                                Image {
                                    anchors.fill: parent
                                    source: stRow.modelData.pictureUrl ?? ""
                                    fillMode: Image.PreserveAspectCrop
                                    asynchronous: true
                                }
                            }

                            Text {
                                Layout.fillWidth: true
                                elide: Text.ElideRight
                                text: stRow.modelData.label ?? ""
                                color: ThemeInk.textStrong
                                font.family: Kit.Tokens.faceInterface
                                font.pixelSize: Math.max(11, Math.round(12 * inspectorPane.host.px))
                                font.weight: (stRow.modelData.isAuto ?? false) ? Kit.Tokens.weightTitle : Kit.Tokens.weightSentence
                            }

                            Text {
                                text: stRow.modelData.whenWords ?? ""
                                color: ThemeInk.muted
                                font.family: Kit.Tokens.faceCode
                                font.pixelSize: Math.max(10, Math.round(10 * inspectorPane.host.px))
                            }
                        }

                        HoverHandler {
                            id: stHover
                        }

                        TapHandler {
                            onTapped: inspectorPane.host.model.launchFromRequested(inspectorPane.host.inspector.path ?? "", stRow.modelData.path ?? "")
                        }
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 1
                color: ThemeInk.hairline
            }

            Text {
                text: inspectorPane.host.chrome.programFactsLabel ?? ""
                color: ThemeInk.muted
                font.family: Kit.Tokens.faceInterface
                font.pixelSize: Math.max(10, Math.round(11 * inspectorPane.host.px))
                font.weight: Kit.Tokens.weightWordmark
                font.letterSpacing: 1.0
            }

            // Key-value facts rows.
            ColumnLayout {
                Layout.fillWidth: true
                spacing: Math.round(6 * inspectorPane.host.px)

                RowLayout {
                    Layout.fillWidth: true
                    Text {
                        Layout.fillWidth: true
                        text: inspectorPane.host.chrome.factCore ?? ""
                        color: ThemeInk.dim
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(11, Math.round(12 * inspectorPane.host.px))
                    }
                    CardPlanet {
                        unit: inspectorPane.host.px
                        side: 12
                        planet: inspectorPane.host.inspector.planet ?? -2
                    }
                    Text {
                        text: inspectorPane.host.inspector.coreLine ?? ""
                        color: ThemeInk.textStrong
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(11, Math.round(12 * inspectorPane.host.px))
                    }
                    CoreSymbol {
                        name: inspectorPane.host.inspector.coreLine ?? ""
                        libretro: (inspectorPane.host.inspector.planet ?? -2) === -1
                        unit: inspectorPane.host.px
                        side: 12
                        fallbackInk: ThemeInk.textStrong
                        cut: ThemeInk.surface
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    Text {
                        Layout.fillWidth: true
                        text: inspectorPane.host.chrome.factPlayed ?? ""
                        color: ThemeInk.dim
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(11, Math.round(12 * inspectorPane.host.px))
                    }
                    Text {
                        text: inspectorPane.host.inspector.playedWords ?? ""
                        color: ThemeInk.textStrong
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(11, Math.round(12 * inspectorPane.host.px))
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    Text {
                        Layout.fillWidth: true
                        text: inspectorPane.host.chrome.factPlayers ?? ""
                        color: ThemeInk.dim
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(11, Math.round(12 * inspectorPane.host.px))
                    }
                    Text {
                        text: inspectorPane.host.inspector.players ?? ""
                        color: ThemeInk.textStrong
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(11, Math.round(12 * inspectorPane.host.px))
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    Text {
                        Layout.fillWidth: true
                        text: inspectorPane.host.chrome.factGenre ?? ""
                        color: ThemeInk.dim
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(11, Math.round(12 * inspectorPane.host.px))
                    }
                    Text {
                        text: inspectorPane.host.inspector.genre ?? ""
                        color: ThemeInk.textStrong
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(11, Math.round(12 * inspectorPane.host.px))
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    Text {
                        Layout.fillWidth: true
                        text: inspectorPane.host.chrome.factFile ?? ""
                        color: ThemeInk.dim
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(11, Math.round(12 * inspectorPane.host.px))
                    }
                    Text {
                        Layout.maximumWidth: Math.round(180 * inspectorPane.host.px)
                        elide: Text.ElideMiddle
                        text: inspectorPane.host.inspector.fileName ?? ""
                        color: ThemeInk.text
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(10, Math.round(11 * inspectorPane.host.px))
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    Text {
                        Layout.fillWidth: true
                        text: inspectorPane.host.chrome.factSize ?? ""
                        color: ThemeInk.dim
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(11, Math.round(12 * inspectorPane.host.px))
                    }
                    Text {
                        text: inspectorPane.host.inspector.sizeWords ?? ""
                        color: ThemeInk.text
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(10, Math.round(11 * inspectorPane.host.px))
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                radius: Math.round(8 * inspectorPane.host.px)
                color: ThemeInk.surfaceRaised
                border.width: 1
                border.color: ThemeInk.hairline
                implicitHeight: contractNoteLabel.implicitHeight + Math.round(16 * inspectorPane.host.px)

                Text {
                    id: contractNoteLabel
                    anchors.fill: parent
                    anchors.margins: Math.round(8 * inspectorPane.host.px)
                    wrapMode: Text.WordWrap
                    text: inspectorPane.host.chrome.contractNote ?? ""
                    color: ThemeInk.dim
                    font.family: Kit.Tokens.faceInterface
                    font.pixelSize: Math.max(10, Math.round(11 * inspectorPane.host.px))
                }
            }

            // Bottom secondary action row: Page, Favourite, Folder.
            RowLayout {
                Layout.fillWidth: true
                spacing: Math.round(6 * inspectorPane.host.px)

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: Math.round(32 * inspectorPane.host.px)
                    radius: Math.round(7 * inspectorPane.host.px)
                    color: ThemeInk.surfaceRaised
                    border.width: 1
                    border.color: ThemeInk.hairline

                    Text {
                        anchors.centerIn: parent
                        text: inspectorPane.host.chrome.detailsLabel ?? ""
                        color: ThemeInk.textStrong
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(11, Math.round(12 * inspectorPane.host.px))
                        font.weight: Kit.Tokens.weightTitle
                    }

                    TapHandler {
                        onTapped: inspectorPane.host.model.pageRequested(inspectorPane.host.selectedPath)
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: Math.round(32 * inspectorPane.host.px)
                    radius: Math.round(7 * inspectorPane.host.px)
                    color: ThemeInk.surfaceRaised
                    border.width: 1
                    border.color: ThemeInk.hairline

                    Text {
                        anchors.centerIn: parent
                        text: (inspectorPane.host.inspector.favourite ?? false) ? (inspectorPane.host.chrome.unfavouriteLabel ?? "") : (inspectorPane.host.chrome.favouriteLabel ?? "")
                        color: ThemeInk.textStrong
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(11, Math.round(12 * inspectorPane.host.px))
                        font.weight: Kit.Tokens.weightTitle
                    }

                    TapHandler {
                        onTapped: inspectorPane.host.model.toggleSelectedFavourite()
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: Math.round(32 * inspectorPane.host.px)
                    radius: Math.round(7 * inspectorPane.host.px)
                    color: ThemeInk.surfaceRaised
                    border.width: 1
                    border.color: ThemeInk.hairline

                    Text {
                        anchors.centerIn: parent
                        text: inspectorPane.host.chrome.folderLabel ?? ""
                        color: ThemeInk.textStrong
                        font.family: Kit.Tokens.faceInterface
                        font.pixelSize: Math.max(11, Math.round(12 * inspectorPane.host.px))
                        font.weight: Kit.Tokens.weightTitle
                    }

                    TapHandler {
                        onTapped: inspectorPane.host.model.openSelectedFolder()
                    }
                }
            }
        }
    }
}
