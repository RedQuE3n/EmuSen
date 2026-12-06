pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit

// Right Soft-Patch Layers column: notice banner, selected layer facts, patch actions, and note box.
Item {
    id: detailWrap
    required property var host

    Column {
        id: rightCol
        objectName: "layersRightCol"
        readonly property var host: detailWrap.host
        x: 1272 * rightCol.host.unit
        y: 136 * rightCol.host.unit
        width: 560 * rightCol.host.unit
        spacing: 16 * rightCol.host.unit

    Rectangle {
        objectName: "layersNoticeBanner"
        visible: (rightCol.host.view?.noticeText ?? "").length > 0
        width: parent.width
        height: 52 * rightCol.host.unit
        radius: 16 * rightCol.host.unit
        color: Qt.alpha(rightCol.host.roseColor, 0.12)
        border.width: 1.5 * rightCol.host.unit
        border.color: rightCol.host.roseColor
        CardLine {
            x: 20 * rightCol.host.unit
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - 40 * rightCol.host.unit
            elide: Text.ElideRight
            unit: rightCol.host.unit
            boardLine: true
            size: 15
            weight: Font.Medium
            color: rightCol.host.roseColor
            text: rightCol.host.view?.noticeText ?? ""
        }
    }

    Rectangle {
        id: detailCard
        objectName: "layersDetailCard"
        width: parent.width
        height: detailCol.height + 48 * rightCol.host.unit
        radius: 22 * rightCol.host.unit
        color: rightCol.host.surfaceColor
        border.width: 1 * rightCol.host.unit
        border.color: rightCol.host.hairlineColor

        Column {
            id: detailCol
            x: 26 * rightCol.host.unit
            y: 24 * rightCol.host.unit
            width: 508 * rightCol.host.unit
            spacing: 10 * rightCol.host.unit

            CardLine {
                objectName: "layersDetailEyebrow"
                unit: rightCol.host.unit
                boardLine: true
                size: 13
                weight: Font.DemiBold
                spacing: 2.08
                capitalization: Font.AllUppercase
                color: rightCol.host.roseColor
                text: rightCol.host.view?.detail?.eyebrow ?? ""
            }

            CardLine {
                objectName: "layersDetailTitle"
                width: parent.width
                elide: Text.ElideRight
                unit: rightCol.host.unit
                boardLine: true
                size: 24
                weight: Font.DemiBold
                color: rightCol.host.inkColor
                text: rightCol.host.view?.detail?.title ?? ""
            }

            Item { width: 1; height: 2 * rightCol.host.unit }

            Repeater {
                model: rightCol.host.view?.detail?.kv
                Item {
                    id: kvRow
                    required property var modelData
                    width: 508 * rightCol.host.unit
                    height: 44 * rightCol.host.unit

                    CardLine {
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        unit: rightCol.host.unit
                        boardLine: true
                        size: 15
                        weight: Font.Normal
                        color: rightCol.host.dimColor
                        text: kvRow.modelData.k ?? ""
                    }

                    CardLine {
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        width: 280 * rightCol.host.unit
                        horizontalAlignment: Text.AlignRight
                        elide: Text.ElideMiddle
                        unit: rightCol.host.unit
                        boardLine: true
                        size: 15.5
                        weight: Font.Normal
                        family: Kit.Tokens.faceCode
                        color: kvRow.modelData.ok === true ? rightCol.host.coronaColor : rightCol.host.inkColor
                        text: kvRow.modelData.v ?? ""
                    }

                    Rectangle {
                        anchors.bottom: parent.bottom
                        width: parent.width
                        height: 1 * rightCol.host.unit
                        color: rightCol.host.hairlineColor
                    }
                }
            }
        }
    }

    Rectangle {
        id: patchActionsCard
        objectName: "layersActionsCard"
        width: parent.width
        height: patchActionsCol.height + 44 * rightCol.host.unit
        radius: 22 * rightCol.host.unit
        color: rightCol.host.surfaceColor
        border.width: 1 * rightCol.host.unit
        border.color: rightCol.host.hairlineColor

        Column {
            id: patchActionsCol
            x: 26 * rightCol.host.unit
            y: 22 * rightCol.host.unit
            width: 508 * rightCol.host.unit
            spacing: 8 * rightCol.host.unit

            CardLine {
                objectName: "layersActionsTitle"
                unit: rightCol.host.unit
                boardLine: true
                size: 13
                weight: Font.DemiBold
                spacing: 1.8
                capitalization: Font.AllUppercase
                color: rightCol.host.dimColor
                text: rightCol.host.view?.actionsCardEyebrow ?? ""
            }

            Item { width: 1; height: 4 * rightCol.host.unit }

            Repeater {
                model: rightCol.host.view?.layersActions
                Item {
                    id: actItem
                    required property int index
                    required property var modelData
                    objectName: "layersAction." + actItem.modelData.key
                    width: 508 * rightCol.host.unit
                    height: 52 * rightCol.host.unit

                    Kit.FocusRing {
                        anchors.fill: parent
                        visible: actItem.modelData.focused === true
                        radius: 14 * rightCol.host.unit
                        gap: 3 * rightCol.host.unit
                        thickness: 2.5 * rightCol.host.unit
                        bandRadius: 19.5 * rightCol.host.unit
                        glowColor: Qt.alpha(Kit.Tokens.glowColor, 0.42)
                        glowBlur: 32 * rightCol.host.unit
                        glowSpread: 6 * rightCol.host.unit
                        pixelScale: rightCol.host.pixelScale
                    }

                    Rectangle {
                        anchors.fill: parent
                        radius: 14 * rightCol.host.unit
                        color: actItem.modelData.focused === true ? rightCol.host.raisedColor : rightCol.host.groundColor
                        border.width: 1 * rightCol.host.unit
                        border.color: rightCol.host.hairlineColor

                        CardLine {
                            x: 16 * rightCol.host.unit
                            anchors.verticalCenter: parent.verticalCenter
                            unit: rightCol.host.unit
                            boardLine: true
                            size: 17
                            weight: Font.DemiBold
                            color: rightCol.host.inkColor
                            text: actItem.modelData.label ?? ""
                        }

                        Rectangle {
                            visible: !(actItem.modelData.steps === true)
                            anchors.right: parent.right
                            anchors.rightMargin: 16 * rightCol.host.unit
                            anchors.verticalCenter: parent.verticalCenter
                            width: chipTxt.width + 18 * rightCol.host.unit
                            height: 26 * rightCol.host.unit
                            radius: 8 * rightCol.host.unit
                            color: rightCol.host.raisedColor
                            border.width: 1 * rightCol.host.unit
                            border.color: rightCol.host.outlineColor
                            CardLine {
                                id: chipTxt
                                anchors.centerIn: parent
                                unit: rightCol.host.unit
                                boardLine: true
                                size: 13
                                weight: Font.Bold
                                family: Kit.Tokens.faceCode
                                color: rightCol.host.mutedColor
                                text: actItem.modelData.chip ?? ""
                            }
                        }

                        Row {
                            visible: actItem.modelData.steps === true
                            anchors.right: parent.right
                            anchors.rightMargin: 16 * rightCol.host.unit
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 10 * rightCol.host.unit

                            CardLine {
                                anchors.verticalCenter: parent.verticalCenter
                                unit: rightCol.host.unit
                                boardLine: true
                                size: 13
                                color: rightCol.host.mutedColor
                                text: rightCol.host.view?.stepLeftGlyph ?? ""
                            }
                            CardLine {
                                anchors.verticalCenter: parent.verticalCenter
                                unit: rightCol.host.unit
                                boardLine: true
                                size: 15.5
                                weight: Font.DemiBold
                                color: rightCol.host.coronaColor
                                text: actItem.modelData.stepVal ?? ""
                            }
                            CardLine {
                                anchors.verticalCenter: parent.verticalCenter
                                unit: rightCol.host.unit
                                boardLine: true
                                size: 13
                                color: rightCol.host.mutedColor
                                text: rightCol.host.view?.stepRightGlyph ?? ""
                            }
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: rightCol.host.tool.eclipseActCode(8, actItem.modelData.key)
                        }
                    }
                }
            }
        }
    }

    Rectangle {
        objectName: "layersNoteBox"
        width: parent.width
        height: noteTextLine.height + 36 * rightCol.host.unit
        radius: 18 * rightCol.host.unit
        color: Qt.alpha(rightCol.host.coronaColor, 0.05)
        border.width: 1 * rightCol.host.unit
        border.color: rightCol.host.hairlineColor

        CardLine {
            id: noteTextLine
            x: 20 * rightCol.host.unit
            y: 18 * rightCol.host.unit
            width: 520 * rightCol.host.unit
            wrapMode: Text.Wrap
            unit: rightCol.host.unit
            boardLine: true
            boardLineHeight: 22
            size: 14.5
            weight: Font.Normal
            color: rightCol.host.mutedColor
            text: rightCol.host.view?.layersNoteText ?? ""
        }
    }
    }
}
