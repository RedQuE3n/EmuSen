pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.App

// ToolTable right aside pane variants: standard card, compressed disc inspector, and structured diagnostic panel.
Item {
    id: asideWrap
    required property var host

    Rectangle {
        id: asideCard
        visible: !asideWrap.host.isStructuredAside
        objectName: !asideWrap.host.isStructuredAside ? (asideWrap.host.view?.asideObjectName ?? "") : ""
        x: 1300 * asideWrap.host.unit
        y: 276 * asideWrap.host.unit + asideWrap.host.topOffset
        width: 524 * asideWrap.host.unit
        height: asideCol.implicitHeight + 64 * asideWrap.host.unit
        radius: 28 * asideWrap.host.unit
        color: Kit.Tokens.inputSurface
        border.width: 1 * asideWrap.host.unit
        border.color: ThemeInk.hairline
        Column {
            id: asideCol
            x: 32 * asideWrap.host.unit
            y: 32 * asideWrap.host.unit
            width: 460 * asideWrap.host.unit
            spacing: 16 * asideWrap.host.unit
            CardLine {
                objectName: !asideWrap.host.isStructuredAside ? (asideWrap.host.view?.asideTitleObjectName ?? "") : ""
                width: asideCol.width
                unit: asideWrap.host.unit
                boardLine: true
                boardLineHeight: 36
                lineHeight: 36
                lineHeightMode: Text.FixedHeight
                wrapMode: Text.WordWrap
                text: asideWrap.host.aside?.title ?? ""
                size: 30
                weight: Font.DemiBold
                color: Kit.Tokens.textStrong
            }
            CardLine {
                objectName: !asideWrap.host.isStructuredAside ? (asideWrap.host.view?.asideSubObjectName ?? "") : ""
                visible: (asideWrap.host.aside?.subtitle ?? "").length > 0
                width: asideCol.width
                unit: asideWrap.host.unit
                boardLine: true
                boardLineHeight: 29
                lineHeight: 29
                lineHeightMode: Text.FixedHeight
                wrapMode: Text.WordWrap
                text: asideWrap.host.aside?.subtitle ?? ""
                size: 20
                weight: Font.Normal
                color: asideWrap.host.aside?.subtitleMuted ? Kit.Tokens.muted : ThemeInk.body
            }
            Loader {
                id: asideMediaLoader
                active: asideWrap.host.asideMediaSlot !== null
                visible: active
                width: asideCol.width
                sourceComponent: asideWrap.host.asideMediaSlot
            }
            Repeater {
                model: asideWrap.host.isStructuredAside ? null : (asideWrap.host.aside?.lines ?? null)
                CardLine {
                    id: asideLine
                    required property var modelData
                    objectName: asideLine.modelData.objectName ?? ""
                    width: asideCol.width
                    unit: asideWrap.host.unit
                    boardLine: true
                    boardLineHeight: 29
                    lineHeight: 29
                    lineHeightMode: Text.FixedHeight
                    wrapMode: Text.WordWrap
                    text: asideLine.modelData.text ?? ""
                    size: 20
                    weight: Font.Normal
                    color: asideLine.modelData.muted ? Kit.Tokens.muted : ThemeInk.body
                }
            }
        }
    }

    Loader {
        id: asideBottomLoader
        active: asideWrap.host.asideBottomSlot !== null && !asideWrap.host.isStructuredAside && height > 40 * asideWrap.host.unit
        visible: active
        x: 1300 * asideWrap.host.unit
        y: asideCard.y + asideCard.height + 14 * asideWrap.host.unit
        width: 524 * asideWrap.host.unit
        height: Math.max(0, 1018 * asideWrap.host.unit - y)
        sourceComponent: asideWrap.host.asideBottomSlot
    }

    // Pilot MAME 0.289 3-Way Verify & Inspector right pane for Compressed Discs (screenCode === 9).
    Rectangle {
        objectName: "compressedAside"
        visible: asideWrap.host.isCompressed
        x: 1300 * asideWrap.host.unit
        y: 276 * asideWrap.host.unit + asideWrap.host.topOffset
        width: 524 * asideWrap.host.unit
        height: Math.max(200 * asideWrap.host.unit, 1018 * asideWrap.host.unit - y)
        radius: 22 * asideWrap.host.unit
        color: Kit.Tokens.inputSurface
        border.width: 1 * asideWrap.host.unit
        border.color: ThemeInk.hairline

        Column {
            anchors.fill: parent
            anchors.margins: 22 * asideWrap.host.unit
            spacing: 12 * asideWrap.host.unit

            CardLine {
                unit: asideWrap.host.unit
                boardLine: true
                text: asideWrap.host.view?.verifyHeading ?? ""
                size: 13
                weight: Font.DemiBold
                spacing: 1.4
                color: Kit.Tokens.muted
            }

            CardLine {
                objectName: "chdAsideTitle"
                width: parent.width
                unit: asideWrap.host.unit
                boardLine: true
                text: asideWrap.host.aside?.title ?? ""
                size: 22
                weight: Font.Bold
                color: Kit.Tokens.textStrong
                elide: Text.ElideRight
            }

            Rectangle {
                objectName: "chdVerifyCard"
                width: parent.width
                height: verCol.implicitHeight + 22 * asideWrap.host.unit
                radius: 14 * asideWrap.host.unit
                color: Kit.Tokens.surfaceRaised
                border.width: 1 * asideWrap.host.unit
                border.color: ThemeInk.hairline
                Column {
                    id: verCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 11 * asideWrap.host.unit
                    spacing: 7 * asideWrap.host.unit
                    CardLine {
                        width: parent.width
                        unit: asideWrap.host.unit
                        boardLine: true
                        text: asideWrap.host.aside?.verifyChdman ?? ""
                        size: 14
                        color: Kit.Tokens.textStrong
                    }
                    CardLine {
                        width: parent.width
                        unit: asideWrap.host.unit
                        boardLine: true
                        text: asideWrap.host.aside?.verifyToc ?? ""
                        size: 14
                        color: Kit.Tokens.textStrong
                    }
                    CardLine {
                        width: parent.width
                        unit: asideWrap.host.unit
                        boardLine: true
                        text: asideWrap.host.aside?.verifySha1 ?? ""
                        size: 14
                        color: Kit.Tokens.textStrong
                    }
                }
            }

            Rectangle {
                objectName: "chdCmdPreview"
                width: parent.width
                height: cmdTxt.implicitHeight + 18 * asideWrap.host.unit
                radius: 10 * asideWrap.host.unit
                color: Kit.Tokens.surface
                border.width: 1 * asideWrap.host.unit
                border.color: ThemeInk.hairline
                CardLine {
                    id: cmdTxt
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.leftMargin: 10 * asideWrap.host.unit
                    anchors.rightMargin: 10 * asideWrap.host.unit
                    unit: asideWrap.host.unit
                    boardLine: true
                    text: asideWrap.host.aside?.chdmanCmd ?? ""
                    size: 12
                    family: Kit.Tokens.faceCode
                    color: Kit.Tokens.muted
                    wrapMode: Text.WrapAnywhere
                    maximumLineCount: 3
                }
            }

            CardLine {
                width: parent.width
                unit: asideWrap.host.unit
                boardLine: true
                text: asideWrap.host.aside?.m3uNote ?? ""
                size: 13
                color: Kit.Tokens.muted
                wrapMode: Text.WordWrap
            }

            Rectangle {
                objectName: "chdSavingsBanner"
                width: parent.width
                height: 54 * asideWrap.host.unit
                radius: 12 * asideWrap.host.unit
                color: Kit.Tokens.surfaceRaised
                border.width: 1 * asideWrap.host.unit
                border.color: ThemeInk.hairline
                Column {
                    anchors.fill: parent
                    anchors.margins: 10 * asideWrap.host.unit
                    spacing: 3 * asideWrap.host.unit
                    CardLine {
                        unit: asideWrap.host.unit
                        boardLine: true
                        text: asideWrap.host.view?.alreadySavedLine ?? ""
                        size: 13
                        weight: Font.DemiBold
                        color: Kit.Tokens.success
                    }
                    CardLine {
                        unit: asideWrap.host.unit
                        boardLine: true
                        text: asideWrap.host.view?.queuePotentialLine ?? ""
                        size: 13
                        weight: Font.Medium
                        color: Kit.Tokens.coronaColor
                    }
                }
            }

            Rectangle {
                objectName: "chdConvertSingleBtn"
                visible: asideWrap.host.aside?.canConvert === true
                width: parent.width
                height: 38 * asideWrap.host.unit
                radius: 19 * asideWrap.host.unit
                color: Kit.Tokens.accent
                CardLine {
                    anchors.centerIn: parent
                    unit: asideWrap.host.unit
                    boardLine: true
                    text: asideWrap.host.aside?.convertSingleLabel ?? ""
                    size: 14
                    weight: Font.DemiBold
                    color: Kit.Tokens.overAccent
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: asideWrap.host.tool.eclipseActCode(4, asideWrap.host.aside?.sourcePath ?? "")
                }
            }

            Rectangle {
                objectName: "chdOpenFolderBtn"
                width: parent.width
                height: 36 * asideWrap.host.unit
                radius: 18 * asideWrap.host.unit
                color: Kit.Tokens.surfaceRaised
                border.width: 1 * asideWrap.host.unit
                border.color: ThemeInk.pillBorder
                CardLine {
                    anchors.centerIn: parent
                    unit: asideWrap.host.unit
                    boardLine: true
                    text: asideWrap.host.view?.openOutputLabel ?? ""
                    size: 14
                    weight: Font.Medium
                    color: Kit.Tokens.textStrong
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: asideWrap.host.tool.eclipseActCode(8, asideWrap.host.aside?.folderPath ?? "")
                }
            }
        }
    }

    Flickable {
        visible: asideWrap.host.isStructuredAside && !asideWrap.host.isCompressed
        x: 1300 * asideWrap.host.unit
        y: 276 * asideWrap.host.unit + asideWrap.host.topOffset
        width: 524 * asideWrap.host.unit
        height: Math.max(120 * asideWrap.host.unit, 1018 * asideWrap.host.unit - y)
        clip: true
        contentWidth: width
        contentHeight: structuredAsideCol.implicitHeight
        boundsBehavior: Flickable.StopAtBounds

        Column {
            id: structuredAsideCol
            width: parent.width
            spacing: 14 * asideWrap.host.unit
            Rectangle {
                objectName: asideWrap.host.isStructuredAside ? (asideWrap.host.view?.asideObjectName ?? "") : ""
                width: parent.width
                height: diagCol.implicitHeight + 52 * asideWrap.host.unit
                radius: 22 * asideWrap.host.unit
                color: Kit.Tokens.inputSurface
                border.width: 1 * asideWrap.host.unit
                border.color: ThemeInk.hairline
                Column {
                    id: diagCol
                    x: 28 * asideWrap.host.unit
                    y: 26 * asideWrap.host.unit
                    width: parent.width - 56 * asideWrap.host.unit
                    spacing: 14 * asideWrap.host.unit
                    Column {
                        width: parent.width
                        spacing: 4 * asideWrap.host.unit
                        CardLine {
                            objectName: "asideEyebrow"
                            width: parent.width
                            unit: asideWrap.host.unit
                            boardLine: true
                            text: asideWrap.host.aside?.eyebrow ?? ""
                            size: 13
                            weight: Font.DemiBold
                            spacing: 2.08
                            capitalization: Font.AllUppercase
                            color: (asideWrap.host.aside?.eyebrowToneCode ?? 0) === 1 ? ThemeInk.rose : ((asideWrap.host.aside?.eyebrowToneCode ?? 0) === 2 ? Kit.Tokens.accent : Kit.Tokens.muted)
                        }
                        CardLine {
                            objectName: asideWrap.host.isStructuredAside ? (asideWrap.host.view?.asideTitleObjectName ?? "") : ""
                            width: parent.width
                            unit: asideWrap.host.unit
                            boardLine: true
                            boardLineHeight: 28
                            lineHeight: 28
                            lineHeightMode: Text.FixedHeight
                            wrapMode: Text.WordWrap
                            text: asideWrap.host.aside?.title ?? ""
                            size: 23
                            weight: Font.Bold
                            family: Kit.Tokens.faceCode
                            color: Kit.Tokens.textStrong
                        }
                    }
                    Rectangle {
                        objectName: "asidePathBox"
                        width: parent.width
                        height: diagPath.implicitHeight + 22 * asideWrap.host.unit
                        radius: 12 * asideWrap.host.unit
                        color: Kit.Tokens.surface
                        border.width: 1 * asideWrap.host.unit
                        border.color: ThemeInk.hairline
                        CardLine {
                            id: diagPath
                            objectName: asideWrap.host.isStructuredAside ? (asideWrap.host.view?.asideSubObjectName ?? "") : ""
                            x: 15 * asideWrap.host.unit
                            y: 11 * asideWrap.host.unit
                            width: parent.width - 30 * asideWrap.host.unit
                            unit: asideWrap.host.unit
                            boardLine: true
                            boardLineHeight: 19
                            lineHeight: 19
                            lineHeightMode: Text.FixedHeight
                            wrapMode: Text.WrapAnywhere
                            text: asideWrap.host.aside?.subtitle ?? ""
                            size: 14
                            weight: Font.Normal
                            family: Kit.Tokens.faceCode
                            color: Kit.Tokens.accent
                        }
                    }
                    Rectangle {
                        objectName: "asideDiagBanner"
                        width: parent.width
                        height: diagWords.implicitHeight + 26 * asideWrap.host.unit
                        radius: 14 * asideWrap.host.unit
                        readonly property int toneCode: asideWrap.host.aside?.eyebrowToneCode ?? 0
                        color: toneCode === 1 ? ThemeInk.errorFill : (toneCode === 2 ? ThemeInk.attentionFill : Kit.Tokens.surfaceRaised)
                        border.width: 1 * asideWrap.host.unit
                        border.color: toneCode === 1 ? ThemeInk.rose : (toneCode === 2 ? ThemeInk.accentSoft : ThemeInk.hairline)
                        CardLine {
                            id: diagWords
                            objectName: asideWrap.host.isStructuredAside ? (asideWrap.host.aside?.diagObjectName ?? "") : ""
                            x: 16 * asideWrap.host.unit
                            y: 13 * asideWrap.host.unit
                            width: parent.width - 32 * asideWrap.host.unit
                            unit: asideWrap.host.unit
                            boardLine: true
                            boardLineHeight: 22
                            lineHeight: 22
                            lineHeightMode: Text.FixedHeight
                            wrapMode: Text.WordWrap
                            text: asideWrap.host.aside?.diagnostic ?? ""
                            size: 15
                            weight: Font.Normal
                            color: Kit.Tokens.textStrong
                        }
                    }
                    Rectangle {
                        width: parent.width
                        height: 1 * asideWrap.host.unit
                        color: ThemeInk.hairline
                    }
                    Column {
                        objectName: "asideFactsList"
                        width: parent.width
                        spacing: 10 * asideWrap.host.unit
                        Repeater {
                            model: asideWrap.host.aside?.facts ?? null
                            Row {
                                id: factRow
                                required property var modelData
                                width: parent.width
                                spacing: 10 * asideWrap.host.unit
                                CardLine {
                                    width: 110 * asideWrap.host.unit
                                    y: (factRow.height - height) / 2
                                    unit: asideWrap.host.unit
                                    boardLine: true
                                    text: factRow.modelData.label ?? ""
                                    size: 15
                                    color: ThemeInk.dim
                                }
                                Row {
                                    id: factValRow
                                    width: parent.width - 120 * asideWrap.host.unit
                                    y: (factRow.height - height) / 2
                                    spacing: 8 * asideWrap.host.unit
                                    CardPlanet {
                                        visible: (factRow.modelData.planet ?? -3) >= 0
                                        y: (factValRow.height - height) / 2
                                        unit: asideWrap.host.unit
                                        planet: factRow.modelData.planet ?? 0
                                        side: 14
                                        glowBlur: 6
                                        glowSpread: 1
                                        pixelScale: asideWrap.host.pixelScale
                                    }
                                    CardLine {
                                        width: parent.width - ((factRow.modelData.planet ?? -3) >= 0 ? 22 * asideWrap.host.unit : 0)
                                        y: (factValRow.height - height) / 2
                                        unit: asideWrap.host.unit
                                        boardLine: true
                                        text: factRow.modelData.value ?? ""
                                        size: 15
                                        family: factRow.modelData.mono ? Kit.Tokens.faceCode : Kit.Tokens.faceText
                                        color: Kit.Tokens.textStrong
                                        elide: Text.ElideRight
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Rectangle {
                objectName: "asideContractCard"
                width: parent.width
                height: contractCol.implicitHeight + 40 * asideWrap.host.unit
                radius: 20 * asideWrap.host.unit
                color: Kit.Tokens.surfaceRaised
                border.width: 1 * asideWrap.host.unit
                border.color: ThemeInk.hairline
                Column {
                    id: contractCol
                    x: 24 * asideWrap.host.unit
                    y: 20 * asideWrap.host.unit
                    width: parent.width - 48 * asideWrap.host.unit
                    spacing: 6 * asideWrap.host.unit
                    CardLine {
                        objectName: "asideContractHeading"
                        width: parent.width
                        unit: asideWrap.host.unit
                        boardLine: true
                        text: asideWrap.host.aside?.contractHeading ?? ""
                        size: 16
                        weight: Font.DemiBold
                        color: Kit.Tokens.textStrong
                    }
                    CardLine {
                        objectName: "asideContractBody"
                        width: parent.width
                        unit: asideWrap.host.unit
                        boardLine: true
                        boardLineHeight: 21
                        lineHeight: 21
                        lineHeightMode: Text.FixedHeight
                        wrapMode: Text.WordWrap
                        text: asideWrap.host.aside?.contractBody ?? ""
                        size: 14
                        weight: Font.Normal
                        color: ThemeInk.body
                    }
                }
            }
            Loader {
                active: asideWrap.host.asideBottomSlot !== null && asideWrap.host.isStructuredAside && !asideWrap.host.isCompressed
                visible: active
                width: parent.width
                height: 158 * asideWrap.host.unit
                sourceComponent: asideWrap.host.asideBottomSlot
            }
        }
    }
}
