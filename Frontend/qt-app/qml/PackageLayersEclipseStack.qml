pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit

// Center Soft-Patch Layers column: header, output banner, patch stack cards, and base ROM card.
Item {
    id: stackWrap
    required property var host

    Item {
        id: stackCol
        objectName: "layersStackCol"
        readonly property var host: stackWrap.host
        x: 480 * stackCol.host.unit
        y: 136 * stackCol.host.unit
        width: 756 * stackCol.host.unit
        height: 950 * stackCol.host.unit

    Flickable {
        anchors.fill: parent
        contentWidth: width
        contentHeight: stackInner.height
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        Column {
            id: stackInner
            width: stackCol.width
            spacing: 0

            Row {
                spacing: 10 * stackCol.host.unit
                Item {
                    width: 15 * stackCol.host.unit
                    height: 15 * stackCol.host.unit
                    anchors.verticalCenter: parent.verticalCenter
                    Rectangle {
                        anchors.centerIn: parent
                        width: 22 * stackCol.host.unit
                        height: 22 * stackCol.host.unit
                        radius: 11 * stackCol.host.unit
                        color: Qt.alpha(Kit.Tokens.glowColor, 0.3)
                    }
                    Rectangle {
                        anchors.fill: parent
                        radius: 7.5 * stackCol.host.unit
                        color: stackCol.host.roseColor
                        border.width: 1 * stackCol.host.unit
                        border.color: Qt.alpha(stackCol.host.inkColor, 0.5)
                    }
                }
                CardLine {
                    objectName: "layersEyebrow"
                    anchors.verticalCenter: parent.verticalCenter
                    unit: stackCol.host.unit
                    boardLine: true
                    size: 13
                    weight: Font.DemiBold
                    spacing: 2.08
                    capitalization: Font.AllUppercase
                    color: stackCol.host.roseColor
                    text: stackCol.host.view?.header?.eyebrow ?? ""
                }
            }

            Item { width: 1; height: 10 * stackCol.host.unit }

            CardLine {
                objectName: "layersTitle"
                width: parent.width
                elide: Text.ElideRight
                unit: stackCol.host.unit
                boardLine: true
                boardLineHeight: 44
                size: 40
                weight: Font.DemiBold
                spacing: -0.6
                color: stackCol.host.inkColor
                text: stackCol.host.view?.header?.title ?? ""
            }

            Item { width: 1; height: 8 * stackCol.host.unit }

            CardLine {
                objectName: "layersSubtitle"
                width: parent.width
                wrapMode: Text.Wrap
                unit: stackCol.host.unit
                boardLine: true
                boardLineHeight: 24
                size: 16.5
                weight: Font.Light
                color: stackCol.host.mutedColor
                text: stackCol.host.view?.layersSubtitle ?? ""
            }

            Item { width: 1; height: 18 * stackCol.host.unit }

            Rectangle {
                id: outputBanner
                objectName: "layersOutputBanner"
                width: parent.width
                height: 54 * stackCol.host.unit
                radius: 16 * stackCol.host.unit
                color: Qt.alpha(stackCol.host.coronaColor, 0.07)
                border.width: 1 * stackCol.host.unit
                border.color: Qt.alpha(stackCol.host.coronaColor, 0.3)

                Row {
                    x: 22 * stackCol.host.unit
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 10 * stackCol.host.unit

                    Rectangle {
                        width: 18 * stackCol.host.unit
                        height: 18 * stackCol.host.unit
                        radius: 9 * stackCol.host.unit
                        color: Qt.alpha(stackCol.host.successColor, 0.25)
                        border.width: 1.5 * stackCol.host.unit
                        border.color: stackCol.host.successColor
                        anchors.verticalCenter: parent.verticalCenter
                    }

                    CardLine {
                        objectName: "layersOutputLabel"
                        anchors.verticalCenter: parent.verticalCenter
                        unit: stackCol.host.unit
                        boardLine: true
                        size: 15.5
                        weight: Font.DemiBold
                        color: stackCol.host.inkColor
                        text: stackCol.host.view?.header?.outputLabel ?? ""
                    }
                }

                CardLine {
                    objectName: "layersOutputMeta"
                    anchors.right: parent.right
                    anchors.rightMargin: 22 * stackCol.host.unit
                    anchors.verticalCenter: parent.verticalCenter
                    unit: stackCol.host.unit
                    boardLine: true
                    size: 13.5
                    weight: Font.Normal
                    family: Kit.Tokens.faceCode
                    color: stackCol.host.coronaColor
                    text: stackCol.host.view?.header?.outputMeta ?? ""
                }
            }

            Item { width: 1; height: 16 * stackCol.host.unit }

            Repeater {
                model: stackCol.host.view?.stack
                Column {
                    id: stackItem
                    required property int index
                    required property var modelData
                    width: stackCol.width

                    Item {
                        id: patchCard
                        objectName: "patchCard." + stackItem.index
                        width: parent.width
                        height: 95 * stackCol.host.unit

                        Kit.FocusRing {
                            objectName: "patchCardRing." + stackItem.index
                            anchors.fill: parent
                            visible: stackItem.modelData.focused === true
                            radius: 20 * stackCol.host.unit
                            gap: 3 * stackCol.host.unit
                            thickness: 2.5 * stackCol.host.unit
                            bandRadius: 25.5 * stackCol.host.unit
                            glowColor: Qt.alpha(Kit.Tokens.glowColor, 0.42)
                            glowBlur: 38 * stackCol.host.unit
                            glowSpread: 7 * stackCol.host.unit
                            pixelScale: stackCol.host.pixelScale
                        }

                        Rectangle {
                            anchors.fill: parent
                            radius: 20 * stackCol.host.unit
                            color: stackItem.modelData.focused === true ? stackCol.host.raisedColor : stackCol.host.surfaceColor
                            border.width: 1 * stackCol.host.unit
                            border.color: stackCol.host.hairlineColor

                            Column {
                                x: 24 * stackCol.host.unit
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width - 200 * stackCol.host.unit
                                spacing: 6 * stackCol.host.unit

                                Row {
                                    spacing: 10 * stackCol.host.unit
                                    Rectangle {
                                        height: 26 * stackCol.host.unit
                                        width: pillText.width + 20 * stackCol.host.unit
                                        radius: 13 * stackCol.host.unit
                                        color: Qt.alpha(stackCol.host.coronaColor, 0.14)
                                        border.width: 1 * stackCol.host.unit
                                        border.color: Qt.alpha(stackCol.host.coronaColor, 0.35)
                                        anchors.verticalCenter: parent.verticalCenter
                                        CardLine {
                                            id: pillText
                                            anchors.centerIn: parent
                                            unit: stackCol.host.unit
                                            boardLine: true
                                            size: 12.5
                                            weight: Font.Bold
                                            family: Kit.Tokens.faceCode
                                            color: stackCol.host.coronaColor
                                            text: stackItem.modelData.pill ?? ""
                                        }
                                    }

                                    CardLine {
                                        objectName: "patchName." + stackItem.index
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: 430 * stackCol.host.unit
                                        elide: Text.ElideRight
                                        unit: stackCol.host.unit
                                        boardLine: true
                                        size: 21
                                        weight: Font.DemiBold
                                        color: stackCol.host.inkColor
                                        text: stackItem.modelData.name ?? ""
                                    }
                                }

                                CardLine {
                                    objectName: "patchMeta." + stackItem.index
                                    width: parent.width
                                    elide: Text.ElideRight
                                    unit: stackCol.host.unit
                                    boardLine: true
                                    size: 14.5
                                    weight: Font.Normal
                                    color: stackCol.host.mutedColor
                                    text: stackItem.modelData.meta ?? ""
                                }
                            }

                            CardLine {
                                anchors.right: parent.right
                                anchors.rightMargin: 24 * stackCol.host.unit
                                anchors.verticalCenter: parent.verticalCenter
                                unit: stackCol.host.unit
                                boardLine: true
                                size: 13.5
                                weight: Font.DemiBold
                                color: stackCol.host.mutedColor
                                text: stackItem.modelData.role ?? ""
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: stackCol.host.tool.eclipseActCode(7, String(stackItem.modelData.stackIndex))
                            }
                        }
                    }

                    Item {
                        width: parent.width
                        height: 34 * stackCol.host.unit
                        Row {
                            x: 46 * stackCol.host.unit
                            height: parent.height
                            spacing: 14 * stackCol.host.unit
                            Rectangle {
                                width: 2 * stackCol.host.unit
                                height: 22 * stackCol.host.unit
                                color: stackCol.host.outlineColor
                                anchors.verticalCenter: parent.verticalCenter
                            }
                            CardLine {
                                anchors.verticalCenter: parent.verticalCenter
                                unit: stackCol.host.unit
                                boardLine: true
                                size: 13
                                weight: Font.Normal
                                color: stackCol.host.dimColor
                                text: stackItem.modelData.linkText ?? ""
                            }
                        }
                    }
                }
            }

            Item {
                id: baseCard
                objectName: "baseRomCard"
                visible: stackCol.host.view?.header?.hasEntry === true
                width: parent.width
                height: 99 * stackCol.host.unit

                Kit.FocusRing {
                    objectName: "baseRomCardRing"
                    anchors.fill: parent
                    visible: stackCol.host.view?.header?.baseFocused === true
                    radius: 20 * stackCol.host.unit
                    gap: 3 * stackCol.host.unit
                    thickness: 2.5 * stackCol.host.unit
                    bandRadius: 25.5 * stackCol.host.unit
                    glowColor: Qt.alpha(Kit.Tokens.glowColor, 0.42)
                    glowBlur: 38 * stackCol.host.unit
                    glowSpread: 7 * stackCol.host.unit
                    pixelScale: stackCol.host.pixelScale
                }

                Rectangle {
                    anchors.fill: parent
                    radius: 20 * stackCol.host.unit
                    color: stackCol.host.baseCardColor
                    border.width: 1.5 * stackCol.host.unit
                    border.color: stackCol.host.outlineColor

                    Rectangle {
                        id: romBadge
                        x: 24 * stackCol.host.unit
                        anchors.verticalCenter: parent.verticalCenter
                        width: 48 * stackCol.host.unit
                        height: 48 * stackCol.host.unit
                        radius: 14 * stackCol.host.unit
                        color: stackCol.host.raisedColor
                        border.width: 1 * stackCol.host.unit
                        border.color: stackCol.host.hairlineColor
                        Rectangle {
                            anchors.centerIn: parent
                            width: 18 * stackCol.host.unit
                            height: 22 * stackCol.host.unit
                            radius: 4 * stackCol.host.unit
                            color: Qt.rgba(0, 0, 0, 0)
                            border.width: 2 * stackCol.host.unit
                            border.color: stackCol.host.coronaColor
                        }
                    }

                    Column {
                        x: 88 * stackCol.host.unit
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - 310 * stackCol.host.unit
                        spacing: 4 * stackCol.host.unit

                        CardLine {
                            objectName: "baseCardTitle"
                            width: parent.width
                            elide: Text.ElideRight
                            unit: stackCol.host.unit
                            boardLine: true
                            size: 19
                            weight: Font.DemiBold
                            color: stackCol.host.inkColor
                            text: stackCol.host.view?.baseCardTitle ?? ""
                        }

                        CardLine {
                            objectName: "baseCardPath"
                            width: parent.width
                            elide: Text.ElideMiddle
                            unit: stackCol.host.unit
                            boardLine: true
                            size: 14
                            weight: Font.Normal
                            family: Kit.Tokens.faceCode
                            color: stackCol.host.mutedColor
                            text: stackCol.host.view?.header?.basePath ?? ""
                        }
                    }

                    Column {
                        anchors.right: parent.right
                        anchors.rightMargin: 24 * stackCol.host.unit
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 6 * stackCol.host.unit

                        Rectangle {
                            anchors.right: parent.right
                            height: 26 * stackCol.host.unit
                            width: baseExtLine.width + 20 * stackCol.host.unit
                            radius: 13 * stackCol.host.unit
                            color: stackCol.host.raisedColor
                            border.width: 1 * stackCol.host.unit
                            border.color: stackCol.host.hairlineColor
                            CardLine {
                                id: baseExtLine
                                anchors.centerIn: parent
                                unit: stackCol.host.unit
                                boardLine: true
                                size: 13
                                weight: Font.Normal
                                family: Kit.Tokens.faceCode
                                color: stackCol.host.coronaColor
                                text: stackCol.host.view?.header?.baseBadge ?? ""
                            }
                        }

                        CardLine {
                            anchors.right: parent.right
                            unit: stackCol.host.unit
                            boardLine: true
                            size: 13
                            weight: Font.DemiBold
                            color: stackCol.host.successColor
                            text: stackCol.host.view?.header?.baseCheck ?? ""
                        }
                    }

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: stackCol.host.tool.eclipseActCode(7, String(stackCol.host.view?.header?.baseIndex ?? 0))
                    }
                }
            }

            Item { width: 1; height: 14 * stackCol.host.unit }

            CardLine {
                objectName: "layersFootnote"
                width: parent.width
                wrapMode: Text.Wrap
                unit: stackCol.host.unit
                boardLine: true
                size: 15.5
                weight: Font.Normal
                color: stackCol.host.mutedColor
                text: stackCol.host.view?.layersFootnote ?? ""
            }
        }
    }
    }
}
