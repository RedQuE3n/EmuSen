pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.App

// Pane 2 (Middle) of CoresEclipse: active console heading and core selector cards.
Rectangle {
    id: midPane
    objectName: "coresMiddlePane"
    required property var host
    required property var asideModel

    readonly property int focusedAsideIndex: midPane.host.focusedAsideIndex
    onFocusedAsideIndexChanged: {
        if (midPane.focusedAsideIndex >= 0 && midPane.focusedAsideIndex < midPane.asideModel.count)
            coreList.positionViewAtIndex(midPane.focusedAsideIndex, ListView.Contain)
    }

    radius: 20 * midPane.host.unit
    color: ThemeInk.glass
    border.width: 1 * midPane.host.unit
    border.color: ThemeInk.hairline

    Column {
        anchors.fill: parent
        anchors.margins: 20 * midPane.host.unit
        spacing: 14 * midPane.host.unit

        Row {
            id: midHead
            width: parent.width
            spacing: 14 * midPane.host.unit
            Item {
                anchors.verticalCenter: parent.verticalCenter
                width: 40 * midPane.host.unit
                height: 40 * midPane.host.unit
                CardPlanet {
                    anchors.fill: parent
                    visible: (midPane.host.aside?.consolePlanet ?? -2) >= 0
                    unit: midPane.host.unit
                    planet: midPane.host.aside?.consolePlanet ?? 0
                    side: 40
                    glowBlur: 12
                    glowSpread: 2
                    glowAlpha: 0.45
                    pixelScale: midPane.host.pixelScale
                }
                CoresEclipseLibretroMark {
                    anchors.fill: parent
                    visible: (midPane.host.aside?.consolePlanet ?? -2) === -1
                    unit: midPane.host.unit
                    side: 40
                    light: Kit.Tokens.muted
                    dark: Kit.Tokens.surface
                }
            }
            Column {
                width: parent.width - 54 * midPane.host.unit
                spacing: 3 * midPane.host.unit
                CardLine {
                    objectName: "asideHeading"
                    width: parent.width
                    unit: midPane.host.unit
                    boardLine: true
                    text: midPane.host.aside?.headingCores ?? ""
                    size: 24
                    weight: Font.Bold
                    color: Kit.Tokens.textStrong
                    elide: Text.ElideRight
                }
                CardLine {
                    objectName: "asideEyebrow"
                    width: parent.width
                    unit: midPane.host.unit
                    boardLine: true
                    text: midPane.host.aside?.activeDefaultLine ?? ""
                    size: 14
                    weight: Font.Normal
                    color: Kit.Tokens.muted
                    elide: Text.ElideRight
                }
            }
        }

        Rectangle {
            width: parent.width
            height: 1 * midPane.host.unit
            color: ThemeInk.hairline
        }

        ListView {
            id: coreList
            objectName: "coresListView"
            width: parent.width
            height: Math.max(100 * midPane.host.unit, midPane.height - midHead.height - 60 * midPane.host.unit)
            clip: true
            spacing: 10 * midPane.host.unit
            boundsBehavior: Flickable.StopAtBounds
            model: midPane.asideModel
            delegate: Item {
                id: coreRow
                required property int index
                required property var model
                readonly property var item: coreRow.model.item
                readonly property int kind: coreRow.item.kind ?? 0
                readonly property bool isSelected: (coreRow.kind === 2 || coreRow.kind === 3) && (coreRow.item.key ?? "") === midPane.host.focusedAsideKey
                readonly property bool isFocused: midPane.host.focusZone === 2 && coreRow.isSelected
                width: coreList.width
                height: coreRow.kind === 0 ? 28 * midPane.host.unit : (coreRow.kind === 1 || coreRow.kind === 4) ? 38 * midPane.host.unit : 92 * midPane.host.unit

                CardLine {
                    visible: coreRow.kind === 0
                    objectName: coreRow.item.objectName ?? ""
                    anchors.verticalCenter: parent.verticalCenter
                    unit: midPane.host.unit
                    boardLine: true
                    text: (coreRow.item.text ?? "").toUpperCase()
                    size: 13
                    weight: Font.DemiBold
                    spacing: 1.4
                    color: Kit.Tokens.muted
                }

                CardLine {
                    visible: coreRow.kind === 1 || coreRow.kind === 4
                    objectName: coreRow.item.objectName ?? ""
                    width: parent.width
                    anchors.verticalCenter: parent.verticalCenter
                    unit: midPane.host.unit
                    boardLine: true
                    text: coreRow.item.text ?? ""
                    size: 14
                    color: Kit.Tokens.muted
                    wrapMode: Text.WordWrap
                    maximumLineCount: 2
                }

                Rectangle {
                    visible: coreRow.kind === 2 || coreRow.kind === 3
                    objectName: coreRow.item.objectName ?? ""
                    anchors.fill: parent
                    radius: 14 * midPane.host.unit
                    color: coreRow.isSelected ? Kit.Tokens.surfaceRaised : Kit.Tokens.inputSurface
                    border.width: coreRow.isFocused ? 2.5 * midPane.host.unit : (coreRow.isSelected ? 1.5 * midPane.host.unit : 1 * midPane.host.unit)
                    border.color: coreRow.isFocused ? Kit.Tokens.coronaColor : (coreRow.isSelected ? ThemeInk.accentSoft : ThemeInk.hairline)

                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            midPane.host.tool.eclipseFocusZoneCode(2)
                            midPane.host.tool.eclipseFocusCore(coreRow.item.key ?? "")
                        }
                    }

                    Row {
                        anchors.fill: parent
                        anchors.leftMargin: 14 * midPane.host.unit
                        anchors.rightMargin: 14 * midPane.host.unit
                        spacing: 12 * midPane.host.unit

                        Item {
                            anchors.verticalCenter: parent.verticalCenter
                            width: 30 * midPane.host.unit
                            height: 30 * midPane.host.unit
                            CardPlanet {
                                anchors.fill: parent
                                visible: coreRow.kind === 2 && (coreRow.item.planet ?? -2) >= 0
                                unit: midPane.host.unit
                                planet: coreRow.item.planet ?? 0
                                side: 30
                                glowBlur: 8
                                glowSpread: 1
                                glowAlpha: 0.4
                                pixelScale: midPane.host.pixelScale
                            }
                            CoresEclipseLibretroMark {
                                anchors.fill: parent
                                visible: coreRow.kind === 3 || (coreRow.item.planet ?? -2) < 0
                                unit: midPane.host.unit
                                side: 28
                                light: Kit.Tokens.muted
                                dark: Kit.Tokens.surface
                            }
                        }

                        Column {
                            anchors.verticalCenter: parent.verticalCenter
                            width: Math.max(120 * midPane.host.unit, parent.width - coreBtnRow.width - 56 * midPane.host.unit)
                            spacing: 4 * midPane.host.unit

                            Row {
                                width: parent.width
                                spacing: 8 * midPane.host.unit
                                CardLine {
                                    objectName: coreRow.item.nameObjectName ?? ""
                                    anchors.verticalCenter: parent.verticalCenter
                                    unit: midPane.host.unit
                                    boardLine: true
                                    text: coreRow.item.name ?? ""
                                    size: 18
                                    weight: Font.DemiBold
                                    color: Kit.Tokens.textStrong
                                }
                                CoreSymbol {
                                    anchors.verticalCenter: parent.verticalCenter
                                    name: coreRow.item.name ?? ""
                                    libretro: coreRow.item.libretro === true
                                    unit: midPane.host.unit
                                    side: 15
                                    fallbackInk: Kit.Tokens.textStrong
                                    cut: Kit.Tokens.surfaceRaised
                                }
                                Rectangle {
                                    visible: coreRow.kind === 2 && (coreRow.item.badge ?? "").length > 0
                                    anchors.verticalCenter: parent.verticalCenter
                                    height: 22 * midPane.host.unit
                                    width: bdgTxt.implicitWidth + 14 * midPane.host.unit
                                    radius: 11 * midPane.host.unit
                                    color: coreRow.item.badgeRose ? ThemeInk.attentionFill : ThemeInk.successFill
                                    CardLine {
                                        id: bdgTxt
                                        anchors.centerIn: parent
                                        unit: midPane.host.unit
                                        boardLine: true
                                        text: coreRow.item.badge ?? ""
                                        size: 11
                                        weight: Font.DemiBold
                                        color: coreRow.item.badgeRose ? Kit.Tokens.attention : Kit.Tokens.success
                                    }
                                }
                                Rectangle {
                                    visible: coreRow.kind === 2 && coreRow.item.hasUpdate === true
                                    anchors.verticalCenter: parent.verticalCenter
                                    height: 22 * midPane.host.unit
                                    width: updTxt.implicitWidth + 14 * midPane.host.unit
                                    radius: 11 * midPane.host.unit
                                    color: ThemeInk.attentionFill
                                    CardLine {
                                        id: updTxt
                                        anchors.centerIn: parent
                                        unit: midPane.host.unit
                                        boardLine: true
                                        text: midPane.host.labels?.updateReadyTag ?? ""
                                        size: 11
                                        weight: Font.DemiBold
                                        color: Kit.Tokens.coronaColor
                                    }
                                }
                                CardLine {
                                    visible: coreRow.kind === 3 && (coreRow.item.size ?? "").length > 0
                                    objectName: coreRow.item.sizeObjectName ?? ""
                                    anchors.verticalCenter: parent.verticalCenter
                                    unit: midPane.host.unit
                                    boardLine: true
                                    text: coreRow.item.size ?? ""
                                    size: 12
                                    family: Kit.Tokens.faceCode
                                    color: Kit.Tokens.muted
                                }
                            }

                            CardLine {
                                objectName: coreRow.item.subObjectName ?? ""
                                width: parent.width
                                unit: midPane.host.unit
                                boardLine: true
                                text: coreRow.kind === 2 ? (coreRow.item.subtitle ?? "") : (coreRow.item.description ?? "")
                                size: 14
                                color: Kit.Tokens.muted
                                elide: Text.ElideRight
                            }
                        }

                        Row {
                            id: coreBtnRow
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 8 * midPane.host.unit
                            CoresEclipseActionPill {
                                unit: midPane.host.unit
                                visible: coreRow.kind === 2 && coreRow.item.canApprove === true
                                primary: true
                                label: midPane.host.labels?.approveBtn ?? ""
                                onTriggered: midPane.host.tool.eclipseActCode(11, coreRow.item.key ?? "")
                            }
                            CoresEclipseActionPill {
                                unit: midPane.host.unit
                                visible: coreRow.kind === 2 && coreRow.item.canDefault === true
                                label: midPane.host.labels?.makeDefaultBtn ?? ""
                                onTriggered: midPane.host.tool.eclipseActCode(2, coreRow.item.key ?? "")
                            }
                            CoresEclipseActionPill {
                                unit: midPane.host.unit
                                visible: coreRow.kind === 2 && coreRow.item.canUpdate === true
                                primary: true
                                label: midPane.host.labels?.updateBtn ?? ""
                                onTriggered: midPane.host.tool.eclipseActCode(1, coreRow.item.key ?? "")
                            }
                            CoresEclipseActionPill {
                                unit: midPane.host.unit
                                visible: coreRow.kind === 3
                                primary: true
                                label: midPane.host.labels?.installBtn ?? ""
                                onTriggered: midPane.host.tool.eclipseActCode(4, coreRow.item.key ?? "")
                            }
                        }
                    }
                }
            }
        }
    }
}
