pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Eclipse Scraper (#66): per-game table, 3-tile media aside, and live Videos/Overwrite toggles.
FocusScope {
    id: root
    objectName: "scraperEclipse"
    required property ToolModel tool
    required property int padFamily
    property real pixelScale: 1
    property int battery: -1
    property string clockText: ""
    signal backed()
    readonly property alias controller: scaffold.controller
    readonly property bool sheetOpen: scaffold.sheetOpen
    readonly property var cfg: scaffold.view?.config ?? ({})
    readonly property bool loginOpen: root.cfg?.loginOpen === true
    readonly property int loginStep: root.cfg?.loginStep ?? 0

    onLoginOpenChanged: {
        if (root.loginOpen) {
            loginTypist.setText("", 0)
            loginKeyboard.forceActiveFocus()
        } else {
            scaffold.forceActiveFocus()
        }
    }
    onLoginStepChanged: {
        if (root.loginOpen) {
            loginTypist.setText("", 0)
            loginKeyboard.forceActiveFocus()
        }
    }

    Kit.KeyboardModel {
        id: loginTypist
        objectName: "scrapeLoginTypist"
        onClosed: (kept) => {
            if (kept) root.tool.eclipseSetField(1, loginTypist.text)
            else root.tool.eclipseActCode(10, root.cfg?.cancelLoginKey ?? "")
        }
    }

    ToolTableEclipse {
        id: scaffold
        anchors.fill: parent
        focus: !root.loginOpen
        inputHeld: root.loginOpen
        tool: root.tool
        padFamily: root.padFamily
        pixelScale: root.pixelScale
        battery: root.battery
        clockText: root.clockText
        tableShown: true
        screenCode: 2
        topSlot: liveMonitorSlot
        topSlotHeight: 92 + ((scaffold.view?.monitor?.shown === true)
            ? (142 + ((scaffold.view?.monitor?.workers?.length ?? 0) > 0 ? 64 : 0) + ((scaffold.view?.monitor?.recentLines?.length ?? 0) > 0 ? 28 : 0) + ((scaffold.view?.monitor?.why ?? "").length > 0 ? 24 : 0))
            : 0)
        asideMediaSlot: mediaTiles
        asideBottomSlot: configPanel
        markBarSlot: optionPills
        onBacked: root.backed()
    }

    Component {
        id: liveMonitorSlot
        Column {
            id: topStack
            spacing: 10 * scaffold.unit

            // Top Pilot control bar: ScreenScraper, Provider, OpenEmu Fallback, Threads 1..6, Account/Quota, and Scrape actions.
            Rectangle {
                objectName: "scrapeTopControls"
                width: parent.width
                height: 44 * scaffold.unit
                radius: 14 * scaffold.unit
                color: Kit.Tokens.surfaceRaised
                border.width: 1 * scaffold.unit
                border.color: ThemeInk.hairline

                Row {
                    anchors.left: parent.left
                    anchors.leftMargin: 10 * scaffold.unit
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 8 * scaffold.unit

                    Rectangle {
                        objectName: "scrapeTopEnabled"
                        height: 30 * scaffold.unit
                        width: topEnTxt.implicitWidth + 20 * scaffold.unit
                        radius: 15 * scaffold.unit
                        color: root.cfg?.enabled === true ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                        border.width: root.cfg?.enabled === true ? 0 : 1 * scaffold.unit
                        border.color: ThemeInk.pillBorder
                        CardLine {
                            id: topEnTxt
                            anchors.centerIn: parent
                            unit: scaffold.unit
                            boardLine: true
                            text: root.cfg?.enabledTopLabel ?? ""
                            size: 13
                            weight: Font.DemiBold
                            color: root.cfg?.enabled === true ? Kit.Tokens.overAccent : Kit.Tokens.text
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.tool.eclipseActCode(15, "")
                        }
                    }

                    Rectangle {
                        objectName: "scrapeProviderPill"
                        height: 30 * scaffold.unit
                        width: provTxt.implicitWidth + 20 * scaffold.unit
                        radius: 15 * scaffold.unit
                        color: Kit.Tokens.inputSurface
                        border.width: 1 * scaffold.unit
                        border.color: ThemeInk.pillBorder
                        CardLine {
                            id: provTxt
                            objectName: "scrapeProviderWords"
                            anchors.centerIn: parent
                            unit: scaffold.unit
                            boardLine: true
                            text: root.cfg?.providerTopLabel ?? ""
                            size: 13
                            color: Kit.Tokens.textStrong
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.tool.eclipseActCode(16, "")
                        }
                    }

                    Rectangle {
                        objectName: "scrapeOpenEmuPill"
                        height: 30 * scaffold.unit
                        width: oeTxt.implicitWidth + 20 * scaffold.unit
                        radius: 15 * scaffold.unit
                        color: root.cfg?.openEmuFallback === true ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                        border.width: root.cfg?.openEmuFallback === true ? 0 : 1 * scaffold.unit
                        border.color: ThemeInk.pillBorder
                        CardLine {
                            id: oeTxt
                            objectName: "scrapeOpenEmuWords"
                            anchors.centerIn: parent
                            unit: scaffold.unit
                            boardLine: true
                            text: root.cfg?.openEmuTopLabel ?? ""
                            size: 13
                            weight: root.cfg?.openEmuFallback === true ? Font.DemiBold : Font.Normal
                            color: root.cfg?.openEmuFallback === true ? Kit.Tokens.overAccent : Kit.Tokens.text
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.tool.eclipseActCode(17, "")
                        }
                    }

                    Rectangle {
                        objectName: "scrapeThreadsPill"
                        height: 30 * scaffold.unit
                        width: thrTxt.implicitWidth + 20 * scaffold.unit
                        radius: 15 * scaffold.unit
                        color: Kit.Tokens.inputSurface
                        border.width: 1 * scaffold.unit
                        border.color: ThemeInk.pillBorder
                        CardLine {
                            id: thrTxt
                            objectName: "scrapeThreadsWords"
                            anchors.centerIn: parent
                            unit: scaffold.unit
                            boardLine: true
                            text: root.cfg?.threadsTopLabel ?? ""
                            size: 13
                            weight: Font.DemiBold
                            family: Kit.Tokens.faceCode
                            color: Kit.Tokens.coronaColor
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.tool.eclipseActCode(18, "")
                        }
                    }
                }

                Row {
                    anchors.right: parent.right
                    anchors.rightMargin: 10 * scaffold.unit
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 8 * scaffold.unit

                    Rectangle {
                        objectName: "scrapeSelectedBtn"
                        visible: (root.cfg?.selectedCount ?? 0) > 0
                        height: 30 * scaffold.unit
                        width: selBtnTxt.implicitWidth + 20 * scaffold.unit
                        radius: 15 * scaffold.unit
                        color: Kit.Tokens.inputSurface
                        border.width: 1 * scaffold.unit
                        border.color: ThemeInk.pillBorder
                        CardLine {
                            id: selBtnTxt
                            anchors.centerIn: parent
                            unit: scaffold.unit
                            boardLine: true
                            text: root.cfg?.scrapeSelectedLabel ?? ""
                            size: 13
                            weight: Font.DemiBold
                            color: Kit.Tokens.textStrong
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.tool.eclipseActCode(19, "")
                        }
                    }

                    Rectangle {
                        objectName: "scrapeAllBtn"
                        height: 30 * scaffold.unit
                        width: allBtnTxt.implicitWidth + 20 * scaffold.unit
                        radius: 15 * scaffold.unit
                        color: Kit.Tokens.inputSurface
                        border.width: 1 * scaffold.unit
                        border.color: ThemeInk.pillBorder
                        CardLine {
                            id: allBtnTxt
                            anchors.centerIn: parent
                            unit: scaffold.unit
                            boardLine: true
                            text: root.cfg?.scrapeAllLabel ?? ""
                            size: 13
                            weight: Font.DemiBold
                            color: Kit.Tokens.textStrong
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.tool.eclipseActCode(20, "")
                        }
                    }

                    Rectangle {
                        objectName: "scrapeFilteredBtn"
                        height: 30 * scaffold.unit
                        width: filtBtnTxt.implicitWidth + 22 * scaffold.unit
                        radius: 15 * scaffold.unit
                        color: Kit.Tokens.accent
                        CardLine {
                            id: filtBtnTxt
                            anchors.centerIn: parent
                            unit: scaffold.unit
                            boardLine: true
                            text: root.cfg?.scrapeFilteredLabel ?? ""
                            size: 13
                            weight: Font.DemiBold
                            color: Kit.Tokens.overAccent
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.tool.eclipseActCode(21, "")
                        }
                    }
                }
            }

            // Status filter pills row (All, Missing Art, Never Scraped, Incomplete, Video Missing, Excluded).
            Row {
                objectName: "scrapeStatusFilterBar"
                width: parent.width
                height: 32 * scaffold.unit
                spacing: 8 * scaffold.unit
                Repeater {
                    model: scaffold.view?.statusFilters ?? []
                    Rectangle {
                        id: sfPill
                        required property var modelData
                        objectName: sfPill.modelData.objectName ?? ""
                        height: 30 * scaffold.unit
                        width: sfTxt.implicitWidth + 22 * scaffold.unit
                        radius: 15 * scaffold.unit
                        color: sfPill.modelData.active === true ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                        border.width: sfPill.modelData.active === true ? 0 : 1 * scaffold.unit
                        border.color: ThemeInk.pillBorder
                        CardLine {
                            id: sfTxt
                            anchors.centerIn: parent
                            unit: scaffold.unit
                            boardLine: true
                            text: sfPill.modelData.label ?? ""
                            size: 13
                            weight: sfPill.modelData.active === true ? Font.DemiBold : Font.Normal
                            color: sfPill.modelData.active === true ? Kit.Tokens.overAccent : Kit.Tokens.muted
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.tool.eclipseActCode(11, sfPill.modelData.key ?? "")
                        }
                    }
                }
            }

            Loader {
                id: monitorCardLoader
                active: scaffold.view?.monitor?.shown === true
                visible: active
                width: parent.width
                height: active ? (138 + ((scaffold.view?.monitor?.workers?.length ?? 0) > 0 ? 64 : 0) + ((scaffold.view?.monitor?.recentLines?.length ?? 0) > 0 ? 28 : 0) + ((scaffold.view?.monitor?.why ?? "").length > 0 ? 24 : 0)) * scaffold.unit : 0
                sourceComponent: Rectangle {
                    id: monitorCard
                    objectName: "scrapeMonitorCard"
                    anchors.fill: parent
                    readonly property var mon: scaffold.view?.monitor ?? ({})
                    readonly property bool isRunning: monitorCard.mon?.running === true
                    readonly property bool isPaused: monitorCard.mon?.paused === true
            radius: 18 * scaffold.unit
            color: Kit.Tokens.surfaceRaised
            border.width: 1 * scaffold.unit
            border.color: monitorCard.isRunning ? Kit.Tokens.coronaColor : ThemeInk.hairline

            Column {
                anchors.fill: parent
                anchors.margins: 16 * scaffold.unit
                spacing: 10 * scaffold.unit

                Item {
                    width: parent.width
                    height: 36 * scaffold.unit
                    Row {
                        anchors.left: parent.left
                        anchors.right: monActionsRow.left
                        anchors.rightMargin: 14 * scaffold.unit
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 10 * scaffold.unit
                        clip: true
                        Rectangle {
                            visible: monitorCard.isRunning && !monitorCard.isPaused
                            anchors.verticalCenter: parent.verticalCenter
                            width: 10 * scaffold.unit
                            height: 10 * scaffold.unit
                            radius: 5 * scaffold.unit
                            color: Kit.Tokens.coronaColor
                        }
                        CardLine {
                            objectName: "monitorHeading"
                            anchors.verticalCenter: parent.verticalCenter
                            unit: scaffold.unit
                            boardLine: true
                            text: monitorCard.mon?.heading ?? ""
                            size: 18
                            weight: Font.DemiBold
                            color: Kit.Tokens.textStrong
                        }
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            height: 26 * scaffold.unit
                            width: doneBadgeText.width + 18 * scaffold.unit
                            radius: 13 * scaffold.unit
                            color: ThemeInk.successFill
                            CardLine {
                                id: doneBadgeText
                                objectName: "monitorDoneBadge"
                                anchors.centerIn: parent
                                unit: scaffold.unit
                                boardLine: true
                                text: monitorCard.mon?.doneBadge ?? ""
                                size: 13
                                weight: Font.DemiBold
                                color: Kit.Tokens.success
                            }
                        }
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            height: 26 * scaffold.unit
                            width: remBadgeText.width + 18 * scaffold.unit
                            radius: 13 * scaffold.unit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * scaffold.unit
                            border.color: ThemeInk.hairline
                            CardLine {
                                id: remBadgeText
                                objectName: "monitorRemainingBadge"
                                anchors.centerIn: parent
                                unit: scaffold.unit
                                boardLine: true
                                text: monitorCard.mon?.remainingBadge ?? ""
                                size: 13
                                weight: Font.Normal
                                color: ThemeInk.body
                            }
                        }
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            height: 26 * scaffold.unit
                            width: wrkBadgeText.width + 18 * scaffold.unit
                            radius: 13 * scaffold.unit
                            color: ThemeInk.attentionFill
                            CardLine {
                                id: wrkBadgeText
                                objectName: "monitorWorkersBadge"
                                anchors.centerIn: parent
                                unit: scaffold.unit
                                boardLine: true
                                text: monitorCard.mon?.workersLabel ?? ""
                                size: 13
                                weight: Font.DemiBold
                                color: Kit.Tokens.coronaColor
                            }
                        }
                        CardLine {
                            objectName: "monitorQuotaLine"
                            anchors.verticalCenter: parent.verticalCenter
                            unit: scaffold.unit
                            boardLine: true
                            text: monitorCard.mon?.failedCountsLine ?? ""
                            size: 13
                            family: Kit.Tokens.faceCode
                            color: Kit.Tokens.muted
                        }
                    }

                    Row {
                        id: monActionsRow
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 8 * scaffold.unit
                        Rectangle {
                            objectName: "monitorPauseBtn"
                            visible: monitorCard.isRunning
                            width: pauseBtnTxt.width + 24 * scaffold.unit
                            height: 32 * scaffold.unit
                            radius: 16 * scaffold.unit
                            color: Kit.Tokens.inputSurface
                            border.width: (monitorCard.mon?.pauseFocused === true) ? 2 * scaffold.unit : 1 * scaffold.unit
                            border.color: (monitorCard.mon?.pauseFocused === true) ? Kit.Tokens.coronaColor : ThemeInk.pillBorder
                            CardLine {
                                id: pauseBtnTxt
                                objectName: "monitorPauseWords"
                                anchors.centerIn: parent
                                unit: scaffold.unit
                                boardLine: true
                                text: monitorCard.mon?.pauseLabel ?? ""
                                size: 14
                                weight: Font.DemiBold
                                color: Kit.Tokens.textStrong
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.tool.eclipseActCode(7, "")
                            }
                        }
                        Rectangle {
                            objectName: "monitorCancelBtn"
                            width: cancelBtnTxt.width + 24 * scaffold.unit
                            height: 32 * scaffold.unit
                            radius: 16 * scaffold.unit
                            color: monitorCard.isRunning ? ThemeInk.errorFill : Kit.Tokens.inputSurface
                            border.width: (monitorCard.mon?.cancelFocused === true) ? 2 * scaffold.unit : 1 * scaffold.unit
                            border.color: (monitorCard.mon?.cancelFocused === true) ? Kit.Tokens.coronaColor : (monitorCard.isRunning ? ThemeInk.rose : ThemeInk.pillBorder)
                            CardLine {
                                id: cancelBtnTxt
                                objectName: "monitorCancelWords"
                                anchors.centerIn: parent
                                unit: scaffold.unit
                                boardLine: true
                                text: monitorCard.mon?.cancelLabel ?? ""
                                size: 14
                                weight: Font.DemiBold
                                color: monitorCard.isRunning ? ThemeInk.rose : Kit.Tokens.textStrong
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.tool.eclipseActCode(8, "")
                            }
                        }
                    }
                }

                Item {
                    width: parent.width
                    height: 20 * scaffold.unit
                    CardLine {
                        objectName: "monitorCountsLine"
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - paceLineTxt.width - 16 * scaffold.unit
                        unit: scaffold.unit
                        boardLine: true
                        text: monitorCard.mon?.countsLine ?? ""
                        size: 13
                        color: ThemeInk.body
                        elide: Text.ElideRight
                    }
                    CardLine {
                        id: paceLineTxt
                        objectName: "monitorPaceLine"
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        unit: scaffold.unit
                        boardLine: true
                        text: monitorCard.mon?.paceLine ?? ""
                        size: 13
                        family: Kit.Tokens.faceCode
                        color: Kit.Tokens.muted
                    }
                }

                CardLine {
                    objectName: "monitorWhyLine"
                    visible: (monitorCard.mon?.why ?? "").length > 0
                    width: parent.width
                    unit: scaffold.unit
                    boardLine: true
                    text: monitorCard.mon?.why ?? ""
                    size: 13
                    weight: Font.DemiBold
                    color: ThemeInk.rose
                    elide: Text.ElideRight
                }

                Rectangle {
                    width: parent.width
                    height: 6 * scaffold.unit
                    radius: 3 * scaffold.unit
                    color: ThemeInk.track
                    Rectangle {
                        x: 0
                        y: 0
                        height: parent.height
                        width: parent.width * (monitorCard.mon?.fraction ?? 0)
                        radius: 3 * scaffold.unit
                        color: Kit.Tokens.accent
                    }
                }

                Row {
                    id: workersRow
                    visible: (monitorCard.mon?.workers?.length ?? 0) > 0
                    width: parent.width
                    spacing: 10 * scaffold.unit
                    readonly property int wCount: Math.max(1, (monitorCard.mon?.workers?.length ?? 1))
                    readonly property real cardW: Math.floor((workersRow.width - (workersRow.wCount - 1) * 10 * scaffold.unit) / workersRow.wCount)
                    Repeater {
                        model: monitorCard.mon?.workers ?? []
                        Rectangle {
                            id: wCard
                            required property var modelData
                            objectName: wCard.modelData.objectName ?? ""
                            width: Math.max(160 * scaffold.unit, workersRow.cardW)
                            height: 54 * scaffold.unit
                            radius: 12 * scaffold.unit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * scaffold.unit
                            border.color: (wCard.modelData.path ?? "") === root.tool.eclipseFocusedKey && (wCard.modelData.path ?? "").length > 0 ? Kit.Tokens.coronaColor : ThemeInk.hairline
                            clip: true
                            Row {
                                anchors.fill: parent
                                anchors.margins: 9 * scaffold.unit
                                spacing: 8 * scaffold.unit
                                Rectangle {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 32 * scaffold.unit
                                    height: 22 * scaffold.unit
                                    radius: 8 * scaffold.unit
                                    color: ThemeInk.attentionFill
                                    CardLine {
                                        anchors.centerIn: parent
                                        unit: scaffold.unit
                                        boardLine: true
                                        text: wCard.modelData.slotBadge ?? ""
                                        family: Kit.Tokens.faceCode
                                        size: 12
                                        weight: Font.Bold
                                        color: Kit.Tokens.coronaColor
                                    }
                                }
                                Column {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: Math.max(80 * scaffold.unit, parent.width - 78 * scaffold.unit)
                                    spacing: 2 * scaffold.unit
                                    CardLine {
                                        width: parent.width
                                        unit: scaffold.unit
                                        boardLine: true
                                        text: wCard.modelData.titleLine ?? ""
                                        size: 13
                                        weight: Font.DemiBold
                                        color: Kit.Tokens.textStrong
                                        elide: Text.ElideRight
                                    }
                                    CardLine {
                                        width: parent.width
                                        unit: scaffold.unit
                                        boardLine: true
                                        text: wCard.modelData.stage ?? ""
                                        size: 11
                                        color: Kit.Tokens.muted
                                        elide: Text.ElideRight
                                    }
                                }
                                CardLine {
                                    anchors.verticalCenter: parent.verticalCenter
                                    unit: scaffold.unit
                                    boardLine: true
                                    text: Words.percent(wCard.modelData.pct ?? 0)
                                    size: 11
                                    weight: Font.Bold
                                    family: Kit.Tokens.faceCode
                                    color: Kit.Tokens.coronaColor
                                }
                            }
                            Rectangle {
                                anchors.left: parent.left
                                anchors.bottom: parent.bottom
                                height: 3 * scaffold.unit
                                width: parent.width * Math.min(1, Math.max(0, (wCard.modelData.pct ?? 0) / 100))
                                color: Kit.Tokens.coronaColor
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: if ((wCard.modelData.path ?? "").length > 0) root.tool.eclipseActCode(6, wCard.modelData.path)
                            }
                        }
                    }
                }

                Row {
                    visible: (monitorCard.mon?.recentLines?.length ?? 0) > 0
                    width: parent.width
                    spacing: 12 * scaffold.unit
                    clip: true
                    Repeater {
                        model: monitorCard.mon?.recentLines ?? []
                        Rectangle {
                            id: recChip
                            required property string modelData
                            height: 22 * scaffold.unit
                            width: recLine.width + 16 * scaffold.unit
                            radius: 11 * scaffold.unit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * scaffold.unit
                            border.color: ThemeInk.hairline
                            CardLine {
                                id: recLine
                                anchors.centerIn: parent
                                unit: scaffold.unit
                                boardLine: true
                                text: recChip.modelData
                                size: 12
                                color: Kit.Tokens.muted
                            }
                        }
                    }
                }
            }
                }
            }
        }
    }

    Component {
        id: mediaTiles
        Row {
            id: tileRow
            spacing: 14 * scaffold.unit
            Repeater {
                model: scaffold.aside.tiles ?? []
                Column {
                    id: tileCol
                    required property var modelData
                    objectName: tileCol.modelData.objectName ?? ""
                    width: 140 * scaffold.unit
                    spacing: 8 * scaffold.unit
                    Rectangle {
                        objectName: tileCol.modelData.boxObjectName ?? ""
                        width: 140 * scaffold.unit
                        height: 105 * scaffold.unit
                        radius: 12 * scaffold.unit
                        clip: true
                        color: tileCol.modelData.present ? ThemeInk.successFill : "transparent"
                        border.width: tileCol.modelData.present ? 0 : 2 * scaffold.unit
                        border.color: ThemeInk.pillBorder
                        Kit.RoundPicture {
                            anchors.fill: parent
                            visible: tileCol.modelData.present && tileCol.modelData.isVideo !== true && (tileCol.modelData.source ?? "").length > 0
                            source: tileCol.modelData.source ?? ""
                            radius: 12 * scaffold.unit
                            crop: true
                            pixelScale: root.pixelScale
                        }
                        Kit.VideoTile {
                            objectName: "scraperVideoPreview"
                            anchors.fill: parent
                            visible: tileCol.modelData.present && tileCol.modelData.isVideo === true && (tileCol.modelData.source ?? "").length > 0
                            source: tileCol.modelData.isVideo === true ? (tileCol.modelData.source ?? "") : ""
                            still: tileCol.modelData.stillSource ?? ""
                            playing: visible && root.visible
                            muted: true
                            fillMode: Image.PreserveAspectCrop
                            delay: 1
                            fade: 0
                        }
                    }
                    CardLine {
                        objectName: tileCol.modelData.labelObjectName ?? ""
                        width: 140 * scaffold.unit
                        unit: scaffold.unit
                        boardLine: true
                        text: tileCol.modelData.label ?? ""
                        size: 17
                        weight: Font.Normal
                        color: Kit.Tokens.muted
                    }
                }
            }
        }
    }

    Component {
        id: optionPills
        Row {
            spacing: 12 * scaffold.unit
            Repeater {
                model: scaffold.view.toggles ?? []
                Item {
                    id: tog
                    required property var modelData
                    objectName: tog.modelData.objectName ?? ""
                    height: 38 * scaffold.unit
                    width: togWords.implicitWidth + 32 * scaffold.unit
                    Kit.FocusRing {
                        visible: tog.modelData.focused === true
                        anchors.fill: togBox
                        radius: 19 * scaffold.unit
                        gap: 3 * scaffold.unit
                        thickness: 3 * scaffold.unit
                        bandRadius: 25 * scaffold.unit
                        glowColor: ThemeInk.glowStrong
                        glowBlur: 32 * scaffold.unit
                        glowSpread: 8 * scaffold.unit
                        pixelScale: root.pixelScale
                    }
                    Rectangle {
                        id: togBox
                        anchors.fill: parent
                        radius: 19 * scaffold.unit
                        color: tog.modelData.on ? Kit.Tokens.accent : "transparent"
                        border.width: tog.modelData.on ? 0 : 2 * scaffold.unit
                        border.color: ThemeInk.pillBorder
                    }
                    CardLine {
                        id: togWords
                        objectName: tog.modelData.labelObjectName ?? ""
                        x: 16 * scaffold.unit
                        y: (parent.height - height) / 2
                        unit: scaffold.unit
                        boardLine: true
                        text: tog.modelData.label ?? ""
                        size: 18
                        weight: tog.modelData.on ? Font.DemiBold : Font.Normal
                        color: tog.modelData.on ? Kit.Tokens.overAccent : Kit.Tokens.muted
                    }
                    MouseArea {
                        anchors.fill: parent
                        onClicked: root.tool.eclipseActCode(4, tog.modelData.key ?? "")
                    }
                }
            }
        }
    }

    Component {
        id: configPanel
        Rectangle {
            id: cfgCard
            objectName: "scrapeConfigCard"
            readonly property var cfg: root.cfg
            readonly property int rightTabIndex: cfgCard.cfg?.rightTabIndex ?? 0
            radius: 22 * scaffold.unit
            color: Kit.Tokens.inputSurface
            border.width: 1 * scaffold.unit
            border.color: ThemeInk.hairline
            clip: true

            component ConfigPill: Item {
                id: cp
                property string label: ""
                property string actionKey: ""
                property string pillObjectName: ""
                property string labelObjectName: ""
                property bool on: false
                property bool focusedPill: false
                property real pillHeight: 30
                property real fontSize: 15
                property real hPad: 14
                objectName: cp.pillObjectName
                height: cp.pillHeight * scaffold.unit
                width: cpWords.implicitWidth + (cp.hPad * 2) * scaffold.unit
                Kit.FocusRing {
                    visible: cp.focusedPill
                    anchors.fill: cpBox
                    radius: cpBox.radius
                    gap: 2 * scaffold.unit
                    thickness: 2 * scaffold.unit
                    bandRadius: cpBox.radius + 4 * scaffold.unit
                    glowColor: ThemeInk.glowStrong
                    glowBlur: 22 * scaffold.unit
                    glowSpread: 5 * scaffold.unit
                    pixelScale: root.pixelScale
                }
                Rectangle {
                    id: cpBox
                    anchors.fill: parent
                    radius: parent.height / 2
                    color: cp.on ? Kit.Tokens.accent : "transparent"
                    border.width: cp.on ? 0 : 1.5 * scaffold.unit
                    border.color: ThemeInk.pillBorder
                }
                CardLine {
                    id: cpWords
                    objectName: cp.labelObjectName
                    x: cp.hPad * scaffold.unit
                    y: (parent.height - height) / 2
                    unit: scaffold.unit
                    boardLine: true
                    text: cp.label
                    size: cp.fontSize
                    weight: cp.on ? Font.DemiBold : Font.Normal
                    color: cp.on ? Kit.Tokens.overAccent : Kit.Tokens.muted
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.tool.eclipseActCode(9, cp.actionKey)
                }
                onFocusedPillChanged: {
                    if (cp.focusedPill && cfgFlickable.height > 0) {
                        const pos = cp.mapToItem(cfgCol, 0, 0)
                        if (pos.y < cfgFlickable.contentY) {
                            cfgFlickable.contentY = pos.y
                        } else if (pos.y + cp.height > cfgFlickable.contentY + cfgFlickable.height) {
                            cfgFlickable.contentY = Math.min(Math.max(0, cfgFlickable.contentHeight - cfgFlickable.height), pos.y + cp.height - cfgFlickable.height)
                        }
                    }
                }
            }

            Flickable {
                id: cfgFlickable
                anchors.fill: parent
                anchors.margins: 16 * scaffold.unit
                contentWidth: width
                contentHeight: cfgCol.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds

                Column {
                    id: cfgCol
                    width: parent.width
                    spacing: 10 * scaffold.unit

                    // 3-tab right panel switcher: Media & Rules | Account & Quota | Live Log.
                    Rectangle {
                        objectName: "scrapeRightTabs"
                        width: parent.width
                        height: 34 * scaffold.unit
                        radius: 17 * scaffold.unit
                        color: Kit.Tokens.surfaceRaised
                        border.width: 1 * scaffold.unit
                        border.color: ThemeInk.hairline
                        Row {
                            anchors.fill: parent
                            anchors.margins: 3 * scaffold.unit
                            spacing: 4 * scaffold.unit
                            Repeater {
                                model: cfgCard.cfg?.rightTabs ?? []
                                Rectangle {
                                    id: tabBtn
                                    required property var modelData
                                    objectName: tabBtn.modelData.name ?? ""
                                    width: Math.floor((parent.width - 8 * scaffold.unit) / 3)
                                    height: parent.height
                                    radius: height / 2
                                    color: tabBtn.modelData.active === true ? Kit.Tokens.accent : "transparent"
                                    CardLine {
                                        anchors.centerIn: parent
                                        unit: scaffold.unit
                                        boardLine: true
                                        text: tabBtn.modelData.label ?? ""
                                        size: 12
                                        weight: tabBtn.modelData.active === true ? Font.DemiBold : Font.Normal
                                        color: tabBtn.modelData.active === true ? Kit.Tokens.overAccent : Kit.Tokens.muted
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: root.tool.eclipseActCode(13, tabBtn.modelData.key ?? "")
                                    }
                                }
                            }
                        }
                    }

                    // Tab 1: Media & Rules.
                    Column {
                        objectName: "scrapeMediaTabPanel"
                        visible: cfgCard.rightTabIndex === 0
                        width: parent.width
                        spacing: 9 * scaffold.unit

                        CardLine {
                            objectName: "scrapeKindsSummary"
                            width: parent.width
                            unit: scaffold.unit
                            boardLine: true
                            text: cfgCard.cfg?.kindsSummary ?? ""
                            size: 14
                            weight: Font.DemiBold
                            color: Kit.Tokens.textStrong
                        }

                        Flow {
                            width: parent.width
                            spacing: 6 * scaffold.unit
                            Repeater {
                                model: cfgCard.cfg?.kinds ?? []
                                ConfigPill {
                                    required property var modelData
                                    pillObjectName: modelData.objectName ?? ""
                                    labelObjectName: modelData.labelObjectName ?? ""
                                    label: modelData.label ?? ""
                                    actionKey: modelData.key ?? ""
                                    on: modelData.on === true
                                    focusedPill: modelData.focused === true
                                    pillHeight: 28
                                    fontSize: 13
                                    hPad: 10
                                }
                            }
                        }

                        CardLine {
                            width: parent.width
                            unit: scaffold.unit
                            boardLine: true
                            text: cfgCard.cfg?.activeRulesHeading ?? ""
                            size: 12
                            weight: Font.DemiBold
                            spacing: 1.2
                            color: Kit.Tokens.muted
                        }

                        Flow {
                            objectName: "scrapeActiveRules"
                            width: parent.width
                            spacing: 6 * scaffold.unit
                            Repeater {
                                model: cfgCard.cfg?.activeRules ?? []
                                ConfigPill {
                                    required property var modelData
                                    label: modelData.label ?? ""
                                    actionKey: modelData.key ?? ""
                                    on: false
                                    pillHeight: 26
                                    fontSize: 12
                                    hPad: 10
                                }
                            }
                        }
                    }

                    // Tab 2: Account & Quota.
                    Column {
                        objectName: "scrapeAccountTabPanel"
                        visible: cfgCard.rightTabIndex === 1
                        width: parent.width
                        spacing: 9 * scaffold.unit

                        Flow {
                            width: parent.width
                            spacing: 8 * scaffold.unit
                            Repeater {
                                model: cfgCard.cfg?.actions ?? []
                                delegate: ConfigPill {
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
                            unit: scaffold.unit
                            boardLine: true
                            text: cfgCard.cfg?.accountSummary ?? ""
                            size: 15
                            color: ThemeInk.body
                            elide: Text.ElideRight
                        }

                        CardLine {
                            objectName: "scrapeQuotaLine"
                            width: parent.width
                            unit: scaffold.unit
                            boardLine: true
                            text: cfgCard.cfg?.quotaLine ?? ""
                            size: 14
                            color: Kit.Tokens.muted
                            elide: Text.ElideRight
                        }

                        Rectangle {
                            width: parent.width
                            height: 6 * scaffold.unit
                            radius: 3 * scaffold.unit
                            color: ThemeInk.track
                            Rectangle {
                                height: parent.height
                                width: parent.width * Math.min(1, Math.max(0, (cfgCard.cfg?.quotaPct ?? 0) / 100))
                                radius: 3 * scaffold.unit
                                color: Kit.Tokens.coronaColor
                            }
                        }

                        CardLine {
                            objectName: "scrapeNoteLine"
                            visible: (cfgCard.cfg?.note ?? "").length > 0
                            width: parent.width
                            unit: scaffold.unit
                            boardLine: true
                            text: cfgCard.cfg?.note ?? ""
                            size: 14
                            color: Kit.Tokens.accent
                            wrapMode: Text.WordWrap
                        }

                        Flow {
                            width: parent.width
                            spacing: 6 * scaffold.unit
                            Repeater {
                                model: cfgCard.cfg?.accountExtraPills ?? []
                                ConfigPill {
                                    required property var modelData
                                    label: modelData.label ?? ""
                                    actionKey: modelData.actionKey ?? ""
                                    on: modelData.on === true
                                    pillHeight: 28
                                    fontSize: 13
                                    hPad: 11
                                }
                            }
                        }
                    }

                    // Tab 3: Live Log.
                    Column {
                        objectName: "scrapeLogTabPanel"
                        visible: cfgCard.rightTabIndex === 2
                        width: parent.width
                        spacing: 6 * scaffold.unit

                        CardLine {
                            visible: (cfgCard.cfg?.liveLogCount ?? 0) === 0
                            width: parent.width
                            unit: scaffold.unit
                            boardLine: true
                            text: cfgCard.cfg?.emptyLogNote ?? ""
                            size: 13
                            color: ThemeInk.dim
                            wrapMode: Text.WordWrap
                        }

                        Repeater {
                            model: cfgCard.cfg?.liveLog ?? []
                            Rectangle {
                                id: logEntry
                                required property var modelData
                                width: parent.width
                                height: 28 * scaffold.unit
                                radius: 8 * scaffold.unit
                                color: Kit.Tokens.surfaceRaised
                                Row {
                                    anchors.fill: parent
                                    anchors.leftMargin: 8 * scaffold.unit
                                    anchors.rightMargin: 8 * scaffold.unit
                                    spacing: 8 * scaffold.unit
                                    CardLine {
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: scaffold.unit
                                        boardLine: true
                                        text: logEntry.modelData.ts ?? ""
                                        size: 11
                                        family: Kit.Tokens.faceCode
                                        color: ThemeInk.dim
                                    }
                                    CardLine {
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: parent.width - 42 * scaffold.unit
                                        unit: scaffold.unit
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

    Kit.Frame {
        id: scrapeLoginOverlay
        objectName: "scrapeLoginOverlay"
        anchors.fill: parent
        visible: root.loginOpen
        focus: root.loginOpen
        onVisibleChanged: if (visible) loginKeyboard.forceActiveFocus()
        z: 30
        form: Kit.Forms.BigScreen
        surfaceDrawn: false
        helpShown: false
        padFamily: root.padFamily
        controller.navigationShown: false
        controller.actionLines: root.loginOpen ? (root.cfg?.loginActionLines ?? "") : ""
        Connections {
            target: scrapeLoginOverlay.controller
            enabled: root.loginOpen
            function onBackDeclined() { root.tool.eclipseActCode(10, root.cfg?.cancelLoginKey ?? "") }
            function onActionInvoked(key) { loginTypist.act(key) }
        }

        Item {
            x: -scrapeLoginOverlay.safeX
            y: -scrapeLoginOverlay.safeY
            width: root.width
            height: root.height

            Rectangle {
                anchors.fill: parent
                color: ThemeInk.glassStrong
                MouseArea {
                    anchors.fill: parent
                }
            }

            Column {
                anchors.horizontalCenter: parent.horizontalCenter
                y: 120 * scaffold.unit
                width: 1446 * scaffold.unit
                spacing: 24 * scaffold.unit

                CardLine {
                    objectName: "scrapeLoginTitle"
                    unit: scaffold.unit
                    boardLine: true
                    text: root.cfg?.loginTitle ?? ""
                    size: 40
                    weight: Font.DemiBold
                    color: Kit.Tokens.text
                }

                CardLine {
                    unit: scaffold.unit
                    boardLine: true
                    text: root.cfg?.loginPrompt ?? ""
                    size: 22
                    weight: Font.Normal
                    color: Kit.Tokens.muted
                }

                Item {
                    width: parent.width
                    height: 104 * scaffold.unit

                    Kit.FocusRing {
                        anchors.fill: parent
                        radius: 52 * scaffold.unit
                        gap: 3 * scaffold.unit
                        thickness: 3 * scaffold.unit
                        glowColor: ThemeInk.glowRing
                        glowBlur: 46 * scaffold.unit
                        glowSpread: 8 * scaffold.unit
                        pixelScale: root.pixelScale
                    }

                    Rectangle {
                        anchors.fill: parent
                        radius: 52 * scaffold.unit
                        color: Kit.Tokens.inputSurface
                    }

                    CardLine {
                        objectName: "scrapeLoginTyped"
                        x: 36 * scaffold.unit
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - 72 * scaffold.unit
                        unit: scaffold.unit
                        boardLine: true
                        text: root.tool.typingDisplay(loginTypist.text, root.cfg?.loginSecret === true)
                        size: 40
                        weight: Font.DemiBold
                        color: Kit.Tokens.text
                        elide: Text.ElideRight
                    }
                }

                EclipseKeyboard {
                    id: loginKeyboard
                    objectName: "scrapeLoginKeyboard"
                    unit: scaffold.unit
                    pixelScale: root.pixelScale
                    typist: loginTypist
                    focus: root.loginOpen
                    activeFocusOnKeys: root.loginOpen
                    eraseIcon: root.cfg?.eraseIcon ?? ""
                    onVisibleChanged: if (visible) forceActiveFocus()
                }
            }

            Item {
                objectName: "scrapeLoginFooter"
                x: 96 * scaffold.unit
                y: root.height - 78 * scaffold.unit
                width: root.width - 192 * scaffold.unit
                height: 38 * scaffold.unit

                EclipseBoardHelpBar {
                    objectName: "scrapeLoginHelp"
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.verticalCenter: parent.verticalCenter
                    controller: scrapeLoginOverlay.controller
                    padFamily: root.padFamily
                    unit: scaffold.unit
                    entriesJson: root.cfg?.loginHelp ?? ""
                }
            }
        }
    }
}
