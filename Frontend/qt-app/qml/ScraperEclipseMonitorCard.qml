pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Inline live monitor card shown while scraping or displaying finished results.
Rectangle {
    id: monitorCard
    objectName: "scrapeMonitorCard"
    required property var host

    readonly property bool isRunning: monitorCard.host.mon?.running === true
    readonly property bool isPaused: monitorCard.host.mon?.paused === true
    radius: 18 * monitorCard.host.unit
    color: Kit.Tokens.surfaceRaised
    border.width: 1 * monitorCard.host.unit
    border.color: monitorCard.isRunning ? Kit.Tokens.coronaColor : ThemeInk.hairline

    Column {
        anchors.fill: parent
        anchors.margins: 14 * monitorCard.host.unit
        spacing: 8 * monitorCard.host.unit
        Item {
            width: parent.width
            height: 34 * monitorCard.host.unit
            Row {
                anchors.left: parent.left
                anchors.right: monActionsRow.left
                anchors.rightMargin: 12 * monitorCard.host.unit
                anchors.verticalCenter: parent.verticalCenter
                spacing: 10 * monitorCard.host.unit
                clip: true
                Rectangle {
                    visible: monitorCard.isRunning && !monitorCard.isPaused
                    anchors.verticalCenter: parent.verticalCenter
                    width: 10 * monitorCard.host.unit
                    height: 10 * monitorCard.host.unit
                    radius: 5 * monitorCard.host.unit
                    color: Kit.Tokens.coronaColor
                }
                CardLine {
                    objectName: "monitorHeading"
                    anchors.verticalCenter: parent.verticalCenter
                    unit: monitorCard.host.unit
                    boardLine: true
                    text: monitorCard.host.mon?.heading ?? ""
                    size: 17
                    weight: Font.DemiBold
                    color: Kit.Tokens.textStrong
                }
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    height: 24 * monitorCard.host.unit
                    width: doneBadgeText.width + 16 * monitorCard.host.unit
                    radius: 12 * monitorCard.host.unit
                    color: ThemeInk.successFill
                    CardLine {
                        id: doneBadgeText
                        objectName: "monitorDoneBadge"
                        anchors.centerIn: parent
                        unit: monitorCard.host.unit
                        boardLine: true
                        text: monitorCard.host.mon?.doneBadge ?? ""
                        size: 12
                        weight: Font.DemiBold
                        color: Kit.Tokens.success
                    }
                }
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    height: 24 * monitorCard.host.unit
                    width: remBadgeText.width + 16 * monitorCard.host.unit
                    radius: 12 * monitorCard.host.unit
                    color: Kit.Tokens.inputSurface
                    border.width: 1 * monitorCard.host.unit
                    border.color: ThemeInk.hairline
                    CardLine {
                        id: remBadgeText
                        objectName: "monitorRemainingBadge"
                        anchors.centerIn: parent
                        unit: monitorCard.host.unit
                        boardLine: true
                        text: monitorCard.host.mon?.remainingBadge ?? ""
                        size: 12
                        color: ThemeInk.body
                    }
                }
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    height: 24 * monitorCard.host.unit
                    width: wrkBadgeText.width + 16 * monitorCard.host.unit
                    radius: 12 * monitorCard.host.unit
                    color: ThemeInk.attentionFill
                    CardLine {
                        id: wrkBadgeText
                        objectName: "monitorWorkersBadge"
                        anchors.centerIn: parent
                        unit: monitorCard.host.unit
                        boardLine: true
                        text: monitorCard.host.mon?.workersLabel ?? ""
                        size: 12
                        weight: Font.DemiBold
                        color: Kit.Tokens.coronaColor
                    }
                }
                CardLine {
                    objectName: "monitorQuotaLine"
                    anchors.verticalCenter: parent.verticalCenter
                    unit: monitorCard.host.unit
                    boardLine: true
                    text: monitorCard.host.mon?.failedCountsLine ?? ""
                    size: 12
                    family: Kit.Tokens.faceCode
                    color: Kit.Tokens.muted
                }
            }
            Row {
                id: monActionsRow
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                spacing: 8 * monitorCard.host.unit
                Rectangle {
                    objectName: "monitorPauseBtn"
                    visible: monitorCard.isRunning
                    width: pauseBtnTxt.width + 22 * monitorCard.host.unit
                    height: 30 * monitorCard.host.unit
                    radius: 15 * monitorCard.host.unit
                    color: Kit.Tokens.inputSurface
                    border.width: (monitorCard.host.mon?.pauseFocused === true ? 2 : 1) * monitorCard.host.unit
                    border.color: monitorCard.host.mon?.pauseFocused === true ? Kit.Tokens.coronaColor : ThemeInk.pillBorder
                    CardLine {
                        id: pauseBtnTxt
                        objectName: "monitorPauseWords"
                        anchors.centerIn: parent
                        unit: monitorCard.host.unit
                        boardLine: true
                        text: monitorCard.host.mon?.pauseLabel ?? ""
                        size: 13
                        weight: Font.DemiBold
                        color: Kit.Tokens.textStrong
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: monitorCard.host.tool.eclipseActCode(7, "")
                    }
                }
                Rectangle {
                    objectName: "monitorCancelBtn"
                    width: cancelBtnTxt.width + 22 * monitorCard.host.unit
                    height: 30 * monitorCard.host.unit
                    radius: 15 * monitorCard.host.unit
                    color: monitorCard.isRunning ? ThemeInk.errorFill : Kit.Tokens.inputSurface
                    border.width: (monitorCard.host.mon?.cancelFocused === true ? 2 : 1) * monitorCard.host.unit
                    border.color: monitorCard.host.mon?.cancelFocused === true ? Kit.Tokens.coronaColor : (monitorCard.isRunning ? ThemeInk.rose : ThemeInk.pillBorder)
                    CardLine {
                        id: cancelBtnTxt
                        objectName: "monitorCancelWords"
                        anchors.centerIn: parent
                        unit: monitorCard.host.unit
                        boardLine: true
                        text: monitorCard.host.mon?.cancelLabel ?? ""
                        size: 13
                        weight: Font.DemiBold
                        color: monitorCard.isRunning ? ThemeInk.rose : Kit.Tokens.textStrong
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: monitorCard.host.tool.eclipseActCode(8, "")
                    }
                }
            }
        }
        Item {
            width: parent.width
            height: 18 * monitorCard.host.unit
            CardLine {
                objectName: "monitorCountsLine"
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - paceLineTxt.width - 16 * monitorCard.host.unit
                unit: monitorCard.host.unit
                boardLine: true
                text: monitorCard.host.mon?.countsLine ?? ""
                size: 13
                color: ThemeInk.body
                elide: Text.ElideRight
            }
            CardLine {
                id: paceLineTxt
                objectName: "monitorPaceLine"
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                unit: monitorCard.host.unit
                boardLine: true
                text: monitorCard.host.mon?.paceLine ?? ""
                size: 13
                family: Kit.Tokens.faceCode
                color: Kit.Tokens.muted
            }
        }
        CardLine {
            objectName: "monitorWhyLine"
            visible: (monitorCard.host.mon?.why ?? "").length > 0
            width: parent.width
            unit: monitorCard.host.unit
            boardLine: true
            text: monitorCard.host.mon?.why ?? ""
            size: 13
            weight: Font.DemiBold
            color: ThemeInk.rose
            elide: Text.ElideRight
        }
        Rectangle {
            width: parent.width
            height: 6 * monitorCard.host.unit
            radius: 3 * monitorCard.host.unit
            color: ThemeInk.track
            Rectangle {
                height: parent.height
                width: parent.width * (monitorCard.host.mon?.fraction ?? 0)
                radius: 3 * monitorCard.host.unit
                color: Kit.Tokens.accent
            }
        }
        Row {
            id: workersRow
            visible: (monitorCard.host.mon?.workers?.length ?? 0) > 0
            width: parent.width
            spacing: 10 * monitorCard.host.unit
            readonly property int wCount: Math.max(1, monitorCard.host.mon?.workers?.length ?? 1)
            readonly property real cardW: Math.floor((workersRow.width - (workersRow.wCount - 1) * 10 * monitorCard.host.unit) / workersRow.wCount)
            Repeater {
                model: monitorCard.host.mon?.workers ?? []
                Rectangle {
                    id: wCard
                    required property var modelData
                    objectName: wCard.modelData.objectName ?? ""
                    width: Math.max(150 * monitorCard.host.unit, workersRow.cardW)
                    height: 52 * monitorCard.host.unit
                    radius: 12 * monitorCard.host.unit
                    color: Kit.Tokens.inputSurface
                    border.width: 1 * monitorCard.host.unit
                    border.color: (wCard.modelData.path ?? "") === monitorCard.host.tool.eclipseFocusedKey && (wCard.modelData.path ?? "").length > 0 ? Kit.Tokens.coronaColor : ThemeInk.hairline
                    clip: true
                    Row {
                        anchors.fill: parent
                        anchors.margins: 8 * monitorCard.host.unit
                        spacing: 8 * monitorCard.host.unit
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            width: 30 * monitorCard.host.unit
                            height: 20 * monitorCard.host.unit
                            radius: 7 * monitorCard.host.unit
                            color: ThemeInk.attentionFill
                            CardLine {
                                anchors.centerIn: parent
                                unit: monitorCard.host.unit
                                boardLine: true
                                text: wCard.modelData.slotBadge ?? ""
                                family: Kit.Tokens.faceCode
                                size: 11
                                weight: Font.Bold
                                color: Kit.Tokens.coronaColor
                            }
                        }
                        Column {
                            anchors.verticalCenter: parent.verticalCenter
                            width: Math.max(70 * monitorCard.host.unit, parent.width - 74 * monitorCard.host.unit)
                            spacing: 2 * monitorCard.host.unit
                            CardLine {
                                width: parent.width
                                unit: monitorCard.host.unit
                                boardLine: true
                                text: wCard.modelData.titleLine ?? ""
                                size: 12
                                weight: Font.DemiBold
                                color: Kit.Tokens.textStrong
                                elide: Text.ElideRight
                            }
                            CardLine {
                                width: parent.width
                                unit: monitorCard.host.unit
                                boardLine: true
                                text: wCard.modelData.stage ?? ""
                                size: 11
                                color: Kit.Tokens.muted
                                elide: Text.ElideRight
                            }
                        }
                        CardLine {
                            anchors.verticalCenter: parent.verticalCenter
                            unit: monitorCard.host.unit
                            boardLine: true
                            text: Words.percent(wCard.modelData.pct ?? 0)
                            size: 11
                            weight: Font.Bold
                            family: Kit.Tokens.faceCode
                            color: Kit.Tokens.coronaColor
                        }
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: if ((wCard.modelData.path ?? "").length > 0) monitorCard.host.tool.eclipseActCode(6, wCard.modelData.path)
                    }
                }
            }
        }
        Row {
            visible: (monitorCard.host.mon?.recentLines?.length ?? 0) > 0
            width: parent.width
            spacing: 10 * monitorCard.host.unit
            clip: true
            Repeater {
                model: monitorCard.host.mon?.recentLines ?? []
                Rectangle {
                    id: recChip
                    required property string modelData
                    height: 22 * monitorCard.host.unit
                    width: recLine.width + 14 * monitorCard.host.unit
                    radius: 11 * monitorCard.host.unit
                    color: Kit.Tokens.inputSurface
                    border.width: 1 * monitorCard.host.unit
                    border.color: ThemeInk.hairline
                    CardLine {
                        id: recLine
                        anchors.centerIn: parent
                        unit: monitorCard.host.unit
                        boardLine: true
                        text: recChip.modelData
                        size: 11
                        color: Kit.Tokens.muted
                    }
                }
            }
        }
    }
}
