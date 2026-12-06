pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Kit as Kit

// Right column: Inspector + Actions, Local Cheat Database, and Add Cheat card (x: 1176, y: 222).
Flickable {
    id: rightColumnFlick
    objectName: "rightColumnFlick"
    required property var host

    readonly property int zoneCode: rightColumnFlick.host.zoneCode
    onZoneCodeChanged: {
        const zc = rightColumnFlick.zoneCode
        if (zc < 7) return
        const target = zc === 7 ? inspectorCard : (zc === 8 ? dbCardRect : (zc === 9 ? addCheatBox : null))
        if (!target) return
        const pad = 10 * rightColumnFlick.host.unit
        const topY = Math.max(0, target.y - pad)
        const botY = target.y + target.height + pad
        const maxY = Math.max(0, rightColumnFlick.contentHeight - rightColumnFlick.height)
        if (topY < rightColumnFlick.contentY) rightColumnFlick.contentY = Math.min(maxY, topY)
        else if (botY > rightColumnFlick.contentY + rightColumnFlick.height) rightColumnFlick.contentY = Math.min(maxY, botY - rightColumnFlick.height)
    }

    x: 1170 * host.unit
    y: 216 * host.unit
    width: parent.width - 1170 * host.unit - 82 * host.unit
    height: parent.height - 216 * host.unit - 88 * host.unit
    contentWidth: width
    contentHeight: rightColumn.implicitHeight + 24 * host.unit
    clip: true
    boundsBehavior: Flickable.StopAtBounds

    Column {
        id: rightColumn
        objectName: "rightColumn"
        x: 6 * rightColumnFlick.host.unit
        y: 6 * rightColumnFlick.host.unit
        width: parent.width - 12 * rightColumnFlick.host.unit
        spacing: 14 * rightColumnFlick.host.unit

        // Card 1: Focused Cheat Inspector.
        Rectangle {
            id: inspectorCard
            objectName: "inspectorCard"
            width: parent.width
            height: inspectorCol.implicitHeight + 48 * rightColumnFlick.host.unit
            radius: 22 * rightColumnFlick.host.unit
            color: rightColumnFlick.host.cardColor
            border.width: 1 * rightColumnFlick.host.unit
            border.color: rightColumnFlick.host.hairlineColor

            Column {
                id: inspectorCol
                x: 26 * rightColumnFlick.host.unit
                y: 24 * rightColumnFlick.host.unit
                width: parent.width - 52 * rightColumnFlick.host.unit
                spacing: 14 * rightColumnFlick.host.unit

                Item {
                    width: parent.width
                    height: inspectorHeadLeft.implicitHeight

                    Column {
                        id: inspectorHeadLeft
                        anchors.left: parent.left
                        width: Math.max(0, stateTagBox.visible ? stateTagBox.x - 14 * rightColumnFlick.host.unit : parent.width)
                        spacing: 6 * rightColumnFlick.host.unit

                        CardLine {
                            unit: rightColumnFlick.host.unit
                            boardLine: true
                            text: rightColumnFlick.host.inspector?.eyebrow ?? ""
                            size: 12.5
                            weight: Font.DemiBold
                            spacing: 1.875
                            capitalization: Font.AllUppercase
                            color: rightColumnFlick.host.dimColor
                        }
                        CardLine {
                            objectName: "inspectorName"
                            width: parent.width
                            unit: rightColumnFlick.host.unit
                            boardLine: true
                            text: rightColumnFlick.host.inspector?.name ?? ""
                            size: 27
                            weight: Font.DemiBold
                            spacing: -0.27
                            color: rightColumnFlick.host.inkColor
                            elide: Text.ElideRight
                        }
                    }

                    Rectangle {
                        id: stateTagBox
                        objectName: "inspectorStateTag"
                        visible: (rightColumnFlick.host.inspector?.stateTag ?? "").length > 0
                        anchors.right: parent.right
                        y: (parent.height - height) / 2
                        width: stateTagLine.implicitWidth + 24 * rightColumnFlick.host.unit
                        height: 30 * rightColumnFlick.host.unit
                        radius: 15 * rightColumnFlick.host.unit
                        color: rightColumnFlick.host.inspector?.stateActive === true ? Qt.alpha(rightColumnFlick.host.coronaColor, 0.12) : rightColumnFlick.host.raisedColor
                        border.width: 1 * rightColumnFlick.host.unit
                        border.color: rightColumnFlick.host.inspector?.stateActive === true ? Qt.alpha(rightColumnFlick.host.coronaColor, 0.45) : rightColumnFlick.host.outlineColor

                        CardLine {
                            id: stateTagLine
                            anchors.centerIn: parent
                            unit: rightColumnFlick.host.unit
                            boardLine: true
                            text: rightColumnFlick.host.inspector?.stateTag ?? ""
                            size: 12.5
                            weight: Font.DemiBold
                            spacing: 1.5
                            color: rightColumnFlick.host.inspector?.stateActive === true ? rightColumnFlick.host.coronaColor : rightColumnFlick.host.mutedColor
                        }
                    }
                }

                Rectangle {
                    objectName: "inspectorCodeBox"
                    width: parent.width
                    height: codeBoxCol.implicitHeight + 30 * rightColumnFlick.host.unit
                    radius: 14 * rightColumnFlick.host.unit
                    color: rightColumnFlick.host.groundColor
                    border.width: 1 * rightColumnFlick.host.unit
                    border.color: rightColumnFlick.host.hairlineColor

                    Column {
                        id: codeBoxCol
                        x: 20 * rightColumnFlick.host.unit
                        y: 15 * rightColumnFlick.host.unit
                        width: parent.width - 40 * rightColumnFlick.host.unit
                        spacing: 5 * rightColumnFlick.host.unit

                        CardLine {
                            objectName: "inspectorCode"
                            width: parent.width
                            unit: rightColumnFlick.host.unit
                            boardLine: true
                            text: rightColumnFlick.host.inspector?.code ?? ""
                            family: Kit.Tokens.faceCode
                            size: 31
                            weight: Font.Bold
                            spacing: 2.48
                            color: rightColumnFlick.host.coronaColor
                            elide: Text.ElideRight
                        }

                        CardLine {
                            objectName: "inspectorDecoded"
                            visible: (rightColumnFlick.host.inspector?.decoded ?? "").length > 0
                            width: parent.width
                            unit: rightColumnFlick.host.unit
                            boardLine: true
                            text: rightColumnFlick.host.inspector?.decoded ?? ""
                            family: Kit.Tokens.faceCode
                            size: 14
                            color: rightColumnFlick.host.mutedColor
                            elide: Text.ElideRight
                        }
                    }
                }

                // Controller-focusable Inspector action row (Zone 7: Edit Cheat, Duplicate, Remove).
                Row {
                    id: inspectorActionsRow
                    objectName: "inspectorActionsRow"
                    visible: rightColumnFlick.host.inspector?.hasCheat === true
                    width: parent.width
                    height: 44 * rightColumnFlick.host.unit
                    spacing: 10 * rightColumnFlick.host.unit

                    CheatsEclipsePillButton {
                        id: inspectorEditWrap
                        objectName: "inspectorEditBtn"
                        host: rightColumnFlick.host
                        coronaTone: true
                        fixedWidth: (parent.width - 20 * rightColumnFlick.host.unit) * 0.36
                        focused: rightColumnFlick.host.zoneCode === 7 && rightColumnFlick.host.ringAllowed && rightColumnFlick.host.inspectorCursor === 0
                        borderColor: inspectorEditWrap.focused ? rightColumnFlick.host.coronaColor : Qt.alpha(rightColumnFlick.host.coronaColor, 0.5)
                        label: rightColumnFlick.host.inspector?.editLabel ?? ""
                        elideLabel: true
                        onActivated: rightColumnFlick.host.tool.eclipseActCode(36, "")
                    }

                    CheatsEclipsePillButton {
                        objectName: "inspectorDuplicateBtn"
                        host: rightColumnFlick.host
                        fixedWidth: (parent.width - 20 * rightColumnFlick.host.unit) * 0.34
                        focused: rightColumnFlick.host.zoneCode === 7 && rightColumnFlick.host.ringAllowed && rightColumnFlick.host.inspectorCursor === 1
                        label: rightColumnFlick.host.inspector?.duplicateLabel ?? ""
                        elideLabel: true
                        onActivated: rightColumnFlick.host.tool.eclipseActCode(34, "")
                    }

                    CheatsEclipsePillButton {
                        id: inspectorRemWrap
                        objectName: "inspectorRemoveBtn"
                        host: rightColumnFlick.host
                        dangerTone: true
                        fixedWidth: (parent.width - 20 * rightColumnFlick.host.unit) * 0.30
                        actionEnabled: rightColumnFlick.host.inspector?.canRemove === true
                        dimWhenDisabled: true
                        focused: rightColumnFlick.host.zoneCode === 7 && rightColumnFlick.host.ringAllowed && rightColumnFlick.host.inspectorCursor === 2 && inspectorRemWrap.actionEnabled
                        label: rightColumnFlick.host.inspector?.removeLabel ?? ""
                        elideLabel: true
                        onActivated: rightColumnFlick.host.tool.eclipseActCode(35, "")
                    }
                }

                CardLine {
                    objectName: "inspectorCopy"
                    visible: (rightColumnFlick.host.inspector?.sentence ?? "").length > 0
                    width: parent.width
                    unit: rightColumnFlick.host.unit
                    boardLine: true
                    boardLineHeight: 24
                    text: rightColumnFlick.host.inspector?.sentence ?? ""
                    size: 16
                    weight: Font.Light
                    color: rightColumnFlick.host.mutedColor
                    wrapMode: Text.WordWrap
                }

                Column {
                    objectName: "inspectorFacts"
                    width: parent.width
                    spacing: 10 * rightColumnFlick.host.unit

                    Rectangle {
                        width: parent.width
                        height: 1
                        color: rightColumnFlick.host.hairlineColor
                    }

                    Repeater {
                        model: rightColumnFlick.host.inspector?.facts ?? null
                        Item {
                            id: factRow
                            required property var modelData
                            width: parent.width
                            height: Math.max(factLabelLine.height, factValRow.height)

                            CardLine {
                                id: factLabelLine
                                x: 0
                                width: 142 * rightColumnFlick.host.unit
                                unit: rightColumnFlick.host.unit
                                boardLine: true
                                text: factRow.modelData.label ?? ""
                                size: 15.5
                                color: rightColumnFlick.host.dimColor
                            }

                            Row {
                                id: factValRow
                                x: 156 * rightColumnFlick.host.unit
                                width: Math.max(0, parent.width - 156 * rightColumnFlick.host.unit)
                                spacing: 8 * rightColumnFlick.host.unit

                                CardPlanet {
                                    visible: (factRow.modelData.planet ?? -3) > -3
                                    y: (parent.height - height) / 2
                                    unit: rightColumnFlick.host.unit
                                    planet: factRow.modelData.planet ?? 0
                                    side: 16
                                    pixelScale: rightColumnFlick.host.pixelScale
                                }

                                CardLine {
                                    width: Math.max(0, factValRow.width - ((factRow.modelData.planet ?? -3) > -3 ? 24 * rightColumnFlick.host.unit : 0))
                                    unit: rightColumnFlick.host.unit
                                    boardLine: true
                                    text: factRow.modelData.value ?? ""
                                    family: factRow.modelData.mono ? Kit.Tokens.faceCode : Kit.Tokens.faceText
                                    size: 15.5
                                    color: rightColumnFlick.host.inkColor
                                    elide: Text.ElideRight
                                }
                            }
                        }
                    }
                }
            }
        }

        CheatsEclipseDbCard {
            id: dbCardRect
            host: rightColumnFlick.host
            width: parent.width
        }

        // Card 3: Add a cheat code (dashed outline card, Zone 9).
        Item {
            id: addCheatBox
            objectName: "addCheatCard"
            visible: rightColumnFlick.host.view?.hasGame === true
            width: parent.width
            height: addCol.implicitHeight + 40 * rightColumnFlick.host.unit

            Kit.FocusRing {
                anchors.fill: parent
                visible: rightColumnFlick.host.zoneCode === 9 && rightColumnFlick.host.ringAllowed
                radius: 22 * rightColumnFlick.host.unit
                gap: 3 * rightColumnFlick.host.unit
                thickness: 2.5 * rightColumnFlick.host.unit
                glowColor: Kit.Tokens.glowColor
                glowBlur: 38 * rightColumnFlick.host.unit
                glowSpread: 7 * rightColumnFlick.host.unit
                pixelScale: rightColumnFlick.host.pixelScale
            }

            Rectangle {
                anchors.fill: parent
                radius: 22 * rightColumnFlick.host.unit
                color: (rightColumnFlick.host.zoneCode === 9 && rightColumnFlick.host.ringAllowed) ? rightColumnFlick.host.raisedColor : rightColumnFlick.host.cardColor
            }

            Shape {
                anchors.fill: parent
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    readonly property real cr: 22 * rightColumnFlick.host.unit
                    fillColor: rightColumnFlick.host.transparentColor
                    strokeColor: (rightColumnFlick.host.zoneCode === 9 && rightColumnFlick.host.ringAllowed) ? rightColumnFlick.host.coronaColor : rightColumnFlick.host.outlineColor
                    strokeWidth: 1.5 * rightColumnFlick.host.unit
                    strokeStyle: ShapePath.DashLine
                    dashPattern: Kit.Tokens.dashPattern
                    startX: cr
                    startY: 0
                    PathLine { x: addCheatBox.width - (22 * rightColumnFlick.host.unit); y: 0 }
                    PathArc { x: addCheatBox.width; y: 22 * rightColumnFlick.host.unit; radiusX: 22 * rightColumnFlick.host.unit; radiusY: 22 * rightColumnFlick.host.unit }
                    PathLine { x: addCheatBox.width; y: addCheatBox.height - (22 * rightColumnFlick.host.unit) }
                    PathArc { x: addCheatBox.width - (22 * rightColumnFlick.host.unit); y: addCheatBox.height; radiusX: 22 * rightColumnFlick.host.unit; radiusY: 22 * rightColumnFlick.host.unit }
                    PathLine { x: 22 * rightColumnFlick.host.unit; y: addCheatBox.height }
                    PathArc { x: 0; y: addCheatBox.height - (22 * rightColumnFlick.host.unit); radiusX: 22 * rightColumnFlick.host.unit; radiusY: 22 * rightColumnFlick.host.unit }
                    PathLine { x: 0; y: 22 * rightColumnFlick.host.unit }
                    PathArc { x: 22 * rightColumnFlick.host.unit; y: 0; radiusX: 22 * rightColumnFlick.host.unit; radiusY: 22 * rightColumnFlick.host.unit }
                }
            }

            Row {
                x: 24 * rightColumnFlick.host.unit
                y: 20 * rightColumnFlick.host.unit
                width: parent.width - 48 * rightColumnFlick.host.unit
                spacing: 18 * rightColumnFlick.host.unit

                Rectangle {
                    y: (parent.height - height) / 2
                    width: viewPillLine.implicitWidth + 24 * rightColumnFlick.host.unit
                    height: 34 * rightColumnFlick.host.unit
                    radius: 17 * rightColumnFlick.host.unit
                    color: rightColumnFlick.host.transparentColor
                    border.width: 1.5 * rightColumnFlick.host.unit
                    border.color: rightColumnFlick.host.mutedColor

                    CardLine {
                        id: viewPillLine
                        anchors.centerIn: parent
                        unit: rightColumnFlick.host.unit
                        boardLine: true
                        text: rightColumnFlick.host.addCard?.pill ?? ""
                        size: 13
                        weight: Font.DemiBold
                        spacing: 0.78
                        color: rightColumnFlick.host.inkColor
                    }
                }

                Column {
                    id: addCol
                    width: parent.width - viewPillLine.implicitWidth - 42 * rightColumnFlick.host.unit
                    spacing: 4 * rightColumnFlick.host.unit
                    CardLine {
                        unit: rightColumnFlick.host.unit
                        boardLine: true
                        text: rightColumnFlick.host.addCard?.title ?? ""
                        size: 19
                        weight: Font.DemiBold
                        color: rightColumnFlick.host.inkColor
                    }
                    CardLine {
                        width: parent.width
                        unit: rightColumnFlick.host.unit
                        boardLine: true
                        text: rightColumnFlick.host.addCard?.copy ?? ""
                        size: 15
                        color: rightColumnFlick.host.mutedColor
                        elide: Text.ElideRight
                    }
                }
            }

            MouseArea {
                anchors.fill: parent
                onClicked: rightColumnFlick.host.tool.eclipseActCode(4, "")
            }
        }
    }
}
