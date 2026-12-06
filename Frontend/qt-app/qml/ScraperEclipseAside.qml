pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.App

// Right Scraper aside pane: 3-tile media preview card and 3-tab config/account/log card.
Column {
    id: asideCol
    required property var host

    x: asideCol.host.padX + asideCol.host.railW + asideCol.host.midW + asideCol.host.colGap * 2
    y: asideCol.host.paneY
    width: asideCol.host.asideW
    height: asideCol.host.paneH
    spacing: 12 * asideCol.host.unit

    Rectangle {
        id: asidePreviewCard
        objectName: asideCol.host.view?.asideObjectName ?? ""
        width: parent.width
        height: 280 * asideCol.host.unit
        radius: 18 * asideCol.host.unit
        color: Kit.Tokens.inputSurface
        border.width: 1 * asideCol.host.unit
        border.color: ThemeInk.hairline
        Column {
            anchors.fill: parent
            anchors.margins: 16 * asideCol.host.unit
            spacing: 8 * asideCol.host.unit
            CardLine {
                objectName: asideCol.host.view?.asideTitleObjectName ?? ""
                width: parent.width
                unit: asideCol.host.unit
                boardLine: true
                text: asideCol.host.aside?.title ?? ""
                size: 20
                weight: Font.DemiBold
                color: Kit.Tokens.textStrong
                elide: Text.ElideRight
            }
            CardLine {
                objectName: asideCol.host.view?.asideSubObjectName ?? ""
                width: parent.width
                unit: asideCol.host.unit
                boardLine: true
                text: asideCol.host.aside?.subtitle ?? ""
                size: 14
                color: Kit.Tokens.muted
                elide: Text.ElideRight
            }
            Row {
                width: parent.width
                spacing: 10 * asideCol.host.unit
                Repeater {
                    model: asideCol.host.aside?.tiles ?? []
                    Column {
                        id: tileCol
                        required property var modelData
                        objectName: tileCol.modelData.objectName ?? ""
                        width: (parent.width - 20 * asideCol.host.unit) / 3
                        spacing: 5 * asideCol.host.unit
                        Rectangle {
                            objectName: tileCol.modelData.boxObjectName ?? ""
                            width: parent.width
                            height: 92 * asideCol.host.unit
                            radius: 10 * asideCol.host.unit
                            clip: true
                            color: tileCol.modelData.present ? ThemeInk.successFill : "transparent"
                            border.width: tileCol.modelData.present ? 0 : 1.5 * asideCol.host.unit
                            border.color: ThemeInk.pillBorder
                            Kit.RoundPicture {
                                anchors.fill: parent
                                visible: tileCol.modelData.present && tileCol.modelData.isVideo !== true && (tileCol.modelData.source ?? "").length > 0
                                source: tileCol.modelData.source ?? ""
                                radius: 10 * asideCol.host.unit
                                crop: true
                                pixelScale: asideCol.host.pixelScale
                            }
                            Kit.VideoTile {
                                objectName: "scraperVideoPreview"
                                anchors.fill: parent
                                visible: tileCol.modelData.present && tileCol.modelData.isVideo === true && (tileCol.modelData.source ?? "").length > 0
                                source: tileCol.modelData.isVideo === true ? (tileCol.modelData.source ?? "") : ""
                                still: tileCol.modelData.stillSource ?? ""
                                playing: visible && asideCol.host.visible
                                muted: true
                                fillMode: Image.PreserveAspectCrop
                                delay: 1
                                fade: 0
                            }
                        }
                        CardLine {
                            objectName: tileCol.modelData.labelObjectName ?? ""
                            width: parent.width
                            unit: asideCol.host.unit
                            boardLine: true
                            text: tileCol.modelData.label ?? ""
                            size: 13
                            color: Kit.Tokens.muted
                            elide: Text.ElideRight
                        }
                    }
                }
            }
            Column {
                width: parent.width
                spacing: 3 * asideCol.host.unit
                Repeater {
                    model: asideCol.host.aside?.lines ?? []
                    CardLine {
                        id: aLine
                        required property var modelData
                        objectName: aLine.modelData.objectName ?? ""
                        width: parent.width
                        unit: asideCol.host.unit
                        boardLine: true
                        text: aLine.modelData.text ?? ""
                        size: 13
                        color: aLine.modelData.muted ? Kit.Tokens.muted : ThemeInk.body
                        elide: Text.ElideRight
                    }
                }
            }
        }
    }

    Rectangle {
        id: cfgCard
        objectName: "scrapeConfigCard"
        readonly property int rightTabIndex: asideCol.host.cfg?.rightTabIndex ?? 0
        width: parent.width
        height: Math.max(120 * asideCol.host.unit, parent.height - asidePreviewCard.height - 12 * asideCol.host.unit)
        radius: 18 * asideCol.host.unit
        color: Kit.Tokens.inputSurface
        border.width: 1 * asideCol.host.unit
        border.color: ThemeInk.hairline
        clip: true

        component ConfigPill: Rectangle {
            id: cp
            property string label: ""
            property string actionKey: ""
            property string pillObjectName: ""
            property string labelObjectName: ""
            property bool on: false
            property bool focusedPill: false
            property real pillHeight: 28
            property real fontSize: 13
            objectName: cp.pillObjectName
            height: cp.pillHeight * asideCol.host.unit
            width: cpWords.implicitWidth + 20 * asideCol.host.unit
            radius: height / 2
            color: cp.on ? Kit.Tokens.accent : "transparent"
            border.width: (cp.focusedPill ? 2 : (cp.on ? 0 : 1.5)) * asideCol.host.unit
            border.color: cp.focusedPill ? Kit.Tokens.coronaColor : ThemeInk.pillBorder
            CardLine {
                id: cpWords
                objectName: cp.labelObjectName
                anchors.centerIn: parent
                unit: asideCol.host.unit
                boardLine: true
                text: cp.label
                size: cp.fontSize
                weight: cp.on ? Font.DemiBold : Font.Normal
                color: cp.on ? Kit.Tokens.overAccent : Kit.Tokens.muted
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: asideCol.host.tool.eclipseActCode(9, cp.actionKey)
            }
        }

        Flickable {
            anchors.fill: parent
            anchors.margins: 14 * asideCol.host.unit
            contentWidth: width
            contentHeight: cfgCol.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            Column {
                id: cfgCol
                width: parent.width
                spacing: 10 * asideCol.host.unit

                Rectangle {
                    objectName: "scrapeRightTabs"
                    width: parent.width
                    height: 34 * asideCol.host.unit
                    radius: 17 * asideCol.host.unit
                    color: Kit.Tokens.surfaceRaised
                    border.width: 1 * asideCol.host.unit
                    border.color: ThemeInk.hairline
                    Row {
                        anchors.fill: parent
                        anchors.margins: 3 * asideCol.host.unit
                        spacing: 4 * asideCol.host.unit
                        Repeater {
                            model: asideCol.host.cfg?.rightTabs ?? []
                            Rectangle {
                                id: tabBtn
                                required property var modelData
                                objectName: tabBtn.modelData.name ?? ""
                                width: Math.floor((parent.width - 8 * asideCol.host.unit) / 3)
                                height: parent.height
                                radius: height / 2
                                color: tabBtn.modelData.active === true ? Kit.Tokens.accent : "transparent"
                                CardLine {
                                    anchors.centerIn: parent
                                    unit: asideCol.host.unit
                                    boardLine: true
                                    text: tabBtn.modelData.label ?? ""
                                    size: 12
                                    weight: tabBtn.modelData.active === true ? Font.DemiBold : Font.Normal
                                    color: tabBtn.modelData.active === true ? Kit.Tokens.overAccent : Kit.Tokens.muted
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: asideCol.host.tool.eclipseActCode(13, tabBtn.modelData.key ?? "")
                                }
                            }
                        }
                    }
                }

                Column {
                    objectName: "scrapeMediaTabPanel"
                    visible: cfgCard.rightTabIndex === 0
                    width: parent.width
                    spacing: 9 * asideCol.host.unit
                    CardLine {
                        objectName: "scrapeKindsSummary"
                        width: parent.width
                        unit: asideCol.host.unit
                        boardLine: true
                        text: asideCol.host.cfg?.kindsSummary ?? ""
                        size: 13
                        weight: Font.DemiBold
                        color: Kit.Tokens.textStrong
                    }
                    Flow {
                        width: parent.width
                        spacing: 6 * asideCol.host.unit
                        Repeater {
                            model: asideCol.host.cfg?.kinds ?? []
                            ConfigPill {
                                required property var modelData
                                pillObjectName: modelData.objectName ?? ""
                                labelObjectName: modelData.labelObjectName ?? ""
                                label: modelData.label ?? ""
                                actionKey: modelData.key ?? ""
                                on: modelData.on === true
                                focusedPill: modelData.focused === true
                            }
                        }
                    }
                    CardLine {
                        width: parent.width
                        unit: asideCol.host.unit
                        boardLine: true
                        text: asideCol.host.cfg?.activeRulesHeading ?? ""
                        size: 12
                        weight: Font.DemiBold
                        spacing: 1.2
                        color: Kit.Tokens.muted
                    }
                    Flow {
                        objectName: "scrapeActiveRules"
                        width: parent.width
                        spacing: 6 * asideCol.host.unit
                        Repeater {
                            model: asideCol.host.cfg?.activeRules ?? []
                            ConfigPill {
                                required property var modelData
                                label: modelData.label ?? ""
                                actionKey: modelData.key ?? ""
                                pillHeight: 26
                                fontSize: 12
                            }
                        }
                    }
                }

                Column {
                    objectName: "scrapeAccountTabPanel"
                    visible: cfgCard.rightTabIndex === 1
                    width: parent.width
                    spacing: 8 * asideCol.host.unit
                    Flow {
                        width: parent.width
                        spacing: 8 * asideCol.host.unit
                        Repeater {
                            model: asideCol.host.cfg?.actions ?? []
                            ConfigPill {
                                required property var modelData
                                pillObjectName: modelData.objectName ?? ""
                                labelObjectName: modelData.labelObjectName ?? ""
                                label: modelData.label ?? ""
                                actionKey: modelData.actionKey ?? ""
                                on: modelData.on === true
                                focusedPill: modelData.focused === true
                            }
                        }
                    }
                    CardLine {
                        objectName: "scrapeAccountLine"
                        width: parent.width
                        unit: asideCol.host.unit
                        boardLine: true
                        text: asideCol.host.cfg?.accountSummary ?? ""
                        size: 14
                        color: ThemeInk.body
                        elide: Text.ElideRight
                    }
                    CardLine {
                        objectName: "scrapeQuotaLine"
                        width: parent.width
                        unit: asideCol.host.unit
                        boardLine: true
                        text: asideCol.host.cfg?.quotaLine ?? ""
                        size: 13
                        color: Kit.Tokens.muted
                        elide: Text.ElideRight
                    }
                    Rectangle {
                        width: parent.width
                        height: 6 * asideCol.host.unit
                        radius: 3 * asideCol.host.unit
                        color: ThemeInk.track
                        Rectangle {
                            height: parent.height
                            width: parent.width * Math.min(1, Math.max(0, (asideCol.host.cfg?.quotaPct ?? 0) / 100))
                            radius: 3 * asideCol.host.unit
                            color: Kit.Tokens.coronaColor
                        }
                    }
                    CardLine {
                        objectName: "scrapeNoteLine"
                        visible: (asideCol.host.cfg?.note ?? "").length > 0
                        width: parent.width
                        unit: asideCol.host.unit
                        boardLine: true
                        text: asideCol.host.cfg?.note ?? ""
                        size: 13
                        color: Kit.Tokens.accent
                        wrapMode: Text.WordWrap
                    }
                }

                Column {
                    objectName: "scrapeLogTabPanel"
                    visible: cfgCard.rightTabIndex === 2
                    width: parent.width
                    spacing: 6 * asideCol.host.unit
                    CardLine {
                        visible: (asideCol.host.cfg?.liveLogCount ?? 0) === 0
                        width: parent.width
                        unit: asideCol.host.unit
                        boardLine: true
                        text: asideCol.host.cfg?.emptyLogNote ?? ""
                        size: 13
                        color: ThemeInk.dim
                        wrapMode: Text.WordWrap
                    }
                    Repeater {
                        model: asideCol.host.cfg?.liveLog ?? []
                        Rectangle {
                            id: logEntry
                            required property var modelData
                            width: parent.width
                            height: 26 * asideCol.host.unit
                            radius: 7 * asideCol.host.unit
                            color: Kit.Tokens.surfaceRaised
                            Row {
                                anchors.fill: parent
                                anchors.leftMargin: 8 * asideCol.host.unit
                                anchors.rightMargin: 8 * asideCol.host.unit
                                spacing: 8 * asideCol.host.unit
                                CardLine {
                                    anchors.verticalCenter: parent.verticalCenter
                                    unit: asideCol.host.unit
                                    boardLine: true
                                    text: logEntry.modelData.ts ?? ""
                                    size: 11
                                    family: Kit.Tokens.faceCode
                                    color: ThemeInk.dim
                                }
                                CardLine {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: parent.width - 40 * asideCol.host.unit
                                    unit: asideCol.host.unit
                                    boardLine: true
                                    text: logEntry.modelData.text ?? ""
                                    size: 12
                                    family: Kit.Tokens.faceCode
                                    color: logEntry.modelData.ok === true ? Kit.Tokens.success : Kit.Tokens.muted
                                    elide: Text.ElideRight
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
