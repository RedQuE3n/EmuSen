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
            else root.tool.eclipseActCode(10, "cancel-login")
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
        topSlotHeight: (scaffold.view?.monitor?.shown === true)
            ? (138 + ((scaffold.view?.monitor?.workers?.length ?? 0) > 0 ? 60 : 0) + ((scaffold.view?.monitor?.recentLines?.length ?? 0) > 0 ? 28 : 0) + ((scaffold.view?.monitor?.why ?? "").length > 0 ? 24 : 0))
            : 0
        asideMediaSlot: mediaTiles
        asideBottomSlot: configPanel
        markBarSlot: optionPills
        onBacked: root.backed()
    }

    Component {
        id: liveMonitorSlot
        Rectangle {
            id: monitorCard
            objectName: "scrapeMonitorCard"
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
                    visible: (monitorCard.mon?.workers?.length ?? 0) > 0
                    spacing: 12 * scaffold.unit
                    Repeater {
                        model: monitorCard.mon?.workers ?? []
                        Rectangle {
                            id: wCard
                            required property var modelData
                            objectName: wCard.modelData.objectName ?? ""
                            width: 420 * scaffold.unit
                            height: 52 * scaffold.unit
                            radius: 12 * scaffold.unit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * scaffold.unit
                            border.color: ThemeInk.hairline
                            Row {
                                anchors.fill: parent
                                anchors.margins: 10 * scaffold.unit
                                spacing: 10 * scaffold.unit
                                Rectangle {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 34 * scaffold.unit
                                    height: 24 * scaffold.unit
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
                                    width: parent.width - 54 * scaffold.unit
                                    spacing: 2 * scaffold.unit
                                    CardLine {
                                        width: parent.width
                                        unit: scaffold.unit
                                        boardLine: true
                                        text: wCard.modelData.titleLine ?? ""
                                        size: 14
                                        weight: Font.DemiBold
                                        color: Kit.Tokens.textStrong
                                        elide: Text.ElideRight
                                    }
                                    CardLine {
                                        width: parent.width
                                        unit: scaffold.unit
                                        boardLine: true
                                        text: wCard.modelData.stage ?? ""
                                        size: 12
                                        color: Kit.Tokens.muted
                                        elide: Text.ElideRight
                                    }
                                }
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.tool.eclipseActCode(6, wCard.modelData.path ?? "")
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
                        color: tileCol.modelData.present ? ThemeInk.successFill : "transparent"
                        border.width: tileCol.modelData.present ? 0 : 2 * scaffold.unit
                        border.color: ThemeInk.pillBorder
                        Kit.RoundPicture {
                            anchors.fill: parent
                            visible: tileCol.modelData.present && (tileCol.modelData.source ?? "").length > 0
                            source: tileCol.modelData.source ?? ""
                            radius: 12 * scaffold.unit
                            crop: true
                            pixelScale: root.pixelScale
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
                anchors.margins: 18 * scaffold.unit
                contentWidth: width
                contentHeight: cfgCol.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds

                Column {
                    id: cfgCol
                    width: parent.width
                    spacing: 10 * scaffold.unit

                    Flow {
                        width: parent.width
                        spacing: 8 * scaffold.unit
                        ConfigPill {
                            pillObjectName: "scrapeEnabledToggle"
                            label: cfgCard.cfg?.enabledLabel ?? "ScreenScraper · On"
                            actionKey: "Scraping"
                            on: cfgCard.cfg?.enabled === true
                            focusedPill: cfgCard.cfg?.enabledFocused === true
                        }
                        ConfigPill {
                            pillObjectName: "scrapeAccountBtn"
                            label: cfgCard.cfg?.accountActionLabel ?? "Log in"
                            actionKey: "login"
                            on: cfgCard.cfg?.signedIn === true
                            focusedPill: cfgCard.cfg?.accountFocused === true
                        }
                        ConfigPill {
                            visible: cfgCard.cfg?.canResume === true
                            pillObjectName: "scrapeResumeBtn"
                            label: cfgCard.cfg?.resumeLabel ?? "Resume"
                            actionKey: "resume"
                            on: false
                            focusedPill: cfgCard.cfg?.resumeFocused === true
                        }
                    }

                    CardLine {
                        objectName: "scrapeAccountLine"
                        width: parent.width
                        unit: scaffold.unit
                        boardLine: true
                        text: cfgCard.cfg?.accountSummary ?? ""
                        size: 16
                        weight: Font.Normal
                        color: ThemeInk.body
                        elide: Text.ElideRight
                    }

                    CardLine {
                        objectName: "scrapeQuotaLine"
                        width: parent.width
                        unit: scaffold.unit
                        boardLine: true
                        text: cfgCard.cfg?.quotaLine ?? ""
                        size: 15
                        weight: Font.Normal
                        color: Kit.Tokens.muted
                        elide: Text.ElideRight
                    }

                    CardLine {
                        objectName: "scrapeNoteLine"
                        visible: (cfgCard.cfg?.note ?? "").length > 0
                        width: parent.width
                        unit: scaffold.unit
                        boardLine: true
                        text: cfgCard.cfg?.note ?? ""
                        size: 15
                        weight: Font.Normal
                        color: Kit.Tokens.accent
                        wrapMode: Text.WordWrap
                    }

                    CardLine {
                        objectName: "scrapeKindsSummary"
                        width: parent.width
                        unit: scaffold.unit
                        boardLine: true
                        text: cfgCard.cfg?.kindsSummary ?? ""
                        size: 15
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
                                fontSize: 14
                                hPad: 11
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
        controller.actionLines: root.loginOpen ? "space Search\ndone Screensaver\n" : ""
        Connections {
            target: scrapeLoginOverlay.controller
            enabled: root.loginOpen
            function onBackDeclined() { root.tool.eclipseActCode(10, "cancel-login") }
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
                        text: root.cfg?.loginSecret === true ? "\u2022".repeat(loginTypist.text.length) : loginTypist.text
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
                    entriesJson: root.cfg?.loginHelp ?? "[]"
                }
            }
        }
    }
}
