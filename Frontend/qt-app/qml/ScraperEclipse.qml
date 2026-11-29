pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Eclipse 2.0 Scraper 3-pane workbench: vertical Systems rail, status filters + game table + mark bar, 3-tile media & tabbed config aside.
FocusScope {
    id: root
    objectName: "scraperEclipse"
    required property ToolModel tool
    required property int padFamily
    property real pixelScale: 1
    property int battery: -1
    property string clockText: ""
    signal backed()

    readonly property real boardHeight: 1200
    readonly property real unit: Kit.CanvasUnits.designHeight / root.boardHeight
    readonly property bool screenShown: root.tool.eclipseScreen === 2
    readonly property var view: root.screenShown ? root.tool.eclipseState : null
    readonly property var aside: root.view?.aside ?? null
    readonly property var cfg: root.view?.config ?? null
    readonly property var mon: root.view?.monitor ?? null
    readonly property bool monShown: root.mon?.shown === true
    readonly property bool loginOpen: root.cfg?.loginOpen === true
    readonly property int loginStep: root.cfg?.loginStep ?? 0
    readonly property int focusedIndex: root.screenShown ? root.tool.eclipseFocusedIndex : -1
    readonly property alias controller: scrapeFrame.controller
    readonly property bool sheetOpen: scrapeFrame.controller.sheetOpen

    readonly property real padX: 56 * root.unit
    readonly property real fullW: Math.max(480 * root.unit, root.width - root.padX * 2)
    readonly property real railW: 256 * root.unit
    readonly property real asideW: 472 * root.unit
    readonly property real colGap: 16 * root.unit
    readonly property real midW: Math.max(300 * root.unit, root.fullW - root.railW - root.asideW - root.colGap * 2)
    readonly property real monH: root.monShown
        ? (138 + ((root.mon?.workers?.length ?? 0) > 0 ? 64 : 0) + ((root.mon?.recentLines?.length ?? 0) > 0 ? 28 : 0) + ((root.mon?.why ?? "").length > 0 ? 24 : 0)) * root.unit
        : 0
    readonly property real paneY: 146 * root.unit + (root.monShown ? root.monH + 10 * root.unit : 0)
    readonly property real paneH: Math.max(200 * root.unit, root.height - root.paneY - 74 * root.unit)

    EclipseListModel {
        id: scrapeRowsModel
        rows: root.screenShown ? root.tool.eclipseRowsJson : ""
    }

    onFocusedIndexChanged: {
        if (root.focusedIndex >= 0 && root.focusedIndex < scrapeRowsModel.count)
            scrapeGameList.positionViewAtIndex(root.focusedIndex, ListView.Contain)
    }
    onLoginOpenChanged: {
        if (root.loginOpen) {
            loginTypist.setText("", 0)
            loginKeyboard.forceActiveFocus()
        } else {
            scrapeKeyScope.forceActiveFocus()
        }
    }
    onLoginStepChanged: {
        if (root.loginOpen) {
            loginTypist.setText("", 0)
            loginKeyboard.forceActiveFocus()
        }
    }

    Binding {
        target: scrapeFrame.controller
        property: "sheetOpen"
        value: false
        when: !root.screenShown
        restoreMode: Binding.RestoreNone
    }

    Kit.KeyboardModel {
        id: loginTypist
        objectName: "scrapeLoginTypist"
        onClosed: (kept) => {
            if (kept) root.tool.eclipseSetField(1, loginTypist.text)
            else root.tool.eclipseActCode(10, root.cfg?.cancelLoginKey ?? "")
        }
    }

    Kit.Backdrop {
        objectName: "scraperBackdrop"
        anchors.fill: parent
        ground: Kit.Tokens.surface
        pixelScale: root.pixelScale
    }
    EclipseLimbBackdrop {
        anchors.fill: parent
        unit: root.unit
        pixelScale: root.pixelScale
    }

    Kit.Frame {
        id: scrapeFrame
        objectName: "scraperEclipseFrame"
        anchors.fill: parent
        focus: !root.loginOpen
        form: Kit.Forms.BigScreen
        surfaceDrawn: false
        helpShown: false
        padFamily: root.padFamily
        controller.navigationShown: false
        controller.actionLines: root.view?.actionLines ?? ""
        Connections {
            target: scrapeFrame.controller
            function onBackDeclined() { root.backed() }
            function onActionInvoked(key) { root.tool.eclipseActionKey(key) }
        }
        FocusScope {
            id: scrapeKeyScope
            anchors.fill: parent
            focus: true
            Keys.onPressed: (event) => {
                if (event.key === Qt.Key_Up) { root.tool.eclipseNav(0); event.accepted = true }
                else if (event.key === Qt.Key_Down) { root.tool.eclipseNav(1); event.accepted = true }
                else if (event.key === Qt.Key_Left) { root.tool.eclipseNav(2); event.accepted = true }
                else if (event.key === Qt.Key_Right) { root.tool.eclipseNav(3); event.accepted = true }
                else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) { root.tool.eclipseNav(4); event.accepted = true }
                else if (event.key === Qt.Key_PageUp) { root.tool.eclipseNav(5); event.accepted = true }
                else if (event.key === Qt.Key_PageDown) { root.tool.eclipseNav(6); event.accepted = true }
            }
        }
    }

    // Compact top breadcrumb bar with inline summary and status pill (no oversized hero title).
    Item {
        objectName: "scraperHeader"
        x: root.padX
        y: 34 * root.unit
        width: root.fullW
        height: 50 * root.unit
        Row {
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            spacing: 18 * root.unit
            Item {
                objectName: "toolMark"
                anchors.verticalCenter: parent.verticalCenter
                width: 30 * root.unit
                height: 30 * root.unit
                Shape {
                    width: 34
                    height: 34
                    scale: parent.width / 34
                    transformOrigin: Item.TopLeft
                    preferredRendererType: Shape.CurveRenderer
                    ShapePath {
                        fillColor: Kit.Tokens.accent
                        strokeColor: "transparent"
                        fillRule: ShapePath.OddEvenFill
                        PathSvg { path: Marks.menuCrescent }
                    }
                }
            }
            Row {
                objectName: "toolTrail"
                anchors.verticalCenter: parent.verticalCenter
                spacing: 12 * root.unit
                Repeater {
                    model: root.view?.trail ?? []
                    Row {
                        id: sCrumb
                        required property var modelData
                        spacing: 12 * root.unit
                        CardLine {
                            objectName: sCrumb.modelData.objectName ?? ""
                            anchors.verticalCenter: parent.verticalCenter
                            unit: root.unit
                            boardLine: true
                            text: sCrumb.modelData.label ?? ""
                            size: 22
                            weight: sCrumb.modelData.current ? Font.DemiBold : Font.Normal
                            color: sCrumb.modelData.current ? Kit.Tokens.textStrong : Kit.Tokens.muted
                            MouseArea {
                                visible: !sCrumb.modelData.current
                                anchors.fill: parent
                                onClicked: root.backed()
                            }
                        }
                        CardLine {
                            objectName: sCrumb.modelData.slashObjectName ?? ""
                            visible: (sCrumb.modelData.slashObjectName ?? "").length > 0
                            anchors.verticalCenter: parent.verticalCenter
                            unit: root.unit
                            boardLine: true
                            text: sCrumb.modelData.slash ?? ""
                            size: 22
                            color: ThemeInk.dim
                        }
                    }
                }
            }
            CardLine {
                objectName: "toolSubtitle"
                anchors.verticalCenter: parent.verticalCenter
                visible: (root.view?.subtitle ?? "").length > 0
                unit: root.unit
                boardLine: true
                text: root.view?.subtitle ?? ""
                size: 16
                color: Kit.Tokens.muted
            }
        }
        Rectangle {
            objectName: "statusPill"
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            visible: root.battery >= 0 || root.clockText.length > 0
            height: 44 * root.unit
            width: sStatusRow.implicitWidth + 32 * root.unit
            radius: 22 * root.unit
            color: ThemeInk.glass
            Row {
                id: sStatusRow
                anchors.centerIn: parent
                spacing: 16 * root.unit
                CardLine {
                    objectName: "battery"
                    visible: root.battery >= 0
                    unit: root.unit
                    boardLine: true
                    text: root.battery + (root.view?.percentSuffix ?? "")
                    size: 19
                    color: Kit.Tokens.textStrong
                }
                CardLine {
                    objectName: "clock"
                    visible: root.clockText.length > 0
                    unit: root.unit
                    boardLine: true
                    text: root.clockText
                    size: 19
                    weight: Font.DemiBold
                    color: Kit.Tokens.textStrong
                }
            }
        }
    }

    // Top Pilot control bar: ScreenScraper, Provider, OpenEmu Fallback, Threads, and Scrape actions.
    Rectangle {
        objectName: "scrapeTopControls"
        x: root.padX
        y: 92 * root.unit
        width: root.fullW
        height: 44 * root.unit
        radius: 14 * root.unit
        color: Kit.Tokens.surfaceRaised
        border.width: 1 * root.unit
        border.color: ThemeInk.hairline

        Row {
            anchors.left: parent.left
            anchors.leftMargin: 10 * root.unit
            anchors.verticalCenter: parent.verticalCenter
            spacing: 8 * root.unit

            Rectangle {
                objectName: "scrapeTopEnabled"
                height: 30 * root.unit
                width: topEnTxt.implicitWidth + 20 * root.unit
                radius: 15 * root.unit
                color: root.cfg?.enabled === true ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                border.width: root.cfg?.enabled === true ? 0 : 1 * root.unit
                border.color: ThemeInk.pillBorder
                CardLine {
                    id: topEnTxt
                    anchors.centerIn: parent
                    unit: root.unit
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
                height: 30 * root.unit
                width: provTxt.implicitWidth + 20 * root.unit
                radius: 15 * root.unit
                color: Kit.Tokens.inputSurface
                border.width: 1 * root.unit
                border.color: ThemeInk.pillBorder
                CardLine {
                    id: provTxt
                    objectName: "scrapeProviderWords"
                    anchors.centerIn: parent
                    unit: root.unit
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
                height: 30 * root.unit
                width: oeTxt.implicitWidth + 20 * root.unit
                radius: 15 * root.unit
                color: root.cfg?.openEmuFallback === true ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                border.width: root.cfg?.openEmuFallback === true ? 0 : 1 * root.unit
                border.color: ThemeInk.pillBorder
                CardLine {
                    id: oeTxt
                    objectName: "scrapeOpenEmuWords"
                    anchors.centerIn: parent
                    unit: root.unit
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
                height: 30 * root.unit
                width: thrTxt.implicitWidth + 20 * root.unit
                radius: 15 * root.unit
                color: Kit.Tokens.inputSurface
                border.width: 1 * root.unit
                border.color: ThemeInk.pillBorder
                CardLine {
                    id: thrTxt
                    objectName: "scrapeThreadsWords"
                    anchors.centerIn: parent
                    unit: root.unit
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
            anchors.rightMargin: 10 * root.unit
            anchors.verticalCenter: parent.verticalCenter
            spacing: 8 * root.unit
            Rectangle {
                objectName: "scrapeSelectedBtn"
                visible: (root.cfg?.selectedCount ?? 0) > 0
                height: 30 * root.unit
                width: selBtnTxt.implicitWidth + 20 * root.unit
                radius: 15 * root.unit
                color: Kit.Tokens.inputSurface
                border.width: 1 * root.unit
                border.color: ThemeInk.pillBorder
                CardLine {
                    id: selBtnTxt
                    anchors.centerIn: parent
                    unit: root.unit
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
                height: 30 * root.unit
                width: allBtnTxt.implicitWidth + 20 * root.unit
                radius: 15 * root.unit
                color: Kit.Tokens.inputSurface
                border.width: 1 * root.unit
                border.color: ThemeInk.pillBorder
                CardLine {
                    id: allBtnTxt
                    anchors.centerIn: parent
                    unit: root.unit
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
                height: 30 * root.unit
                width: filtBtnTxt.implicitWidth + 22 * root.unit
                radius: 15 * root.unit
                color: Kit.Tokens.accent
                CardLine {
                    id: filtBtnTxt
                    anchors.centerIn: parent
                    unit: root.unit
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

    // Inline live monitor card while scraping or showing finished results.
    Loader {
        id: monitorCardLoader
        active: root.monShown
        visible: active
        x: root.padX
        y: 146 * root.unit
        width: root.fullW
        height: root.monH
        sourceComponent: Rectangle {
            id: monitorCard
            objectName: "scrapeMonitorCard"
            anchors.fill: parent
            readonly property bool isRunning: root.mon?.running === true
            readonly property bool isPaused: root.mon?.paused === true
            radius: 18 * root.unit
            color: Kit.Tokens.surfaceRaised
            border.width: 1 * root.unit
            border.color: monitorCard.isRunning ? Kit.Tokens.coronaColor : ThemeInk.hairline
            Column {
                anchors.fill: parent
                anchors.margins: 14 * root.unit
                spacing: 8 * root.unit
                Item {
                    width: parent.width
                    height: 34 * root.unit
                    Row {
                        anchors.left: parent.left
                        anchors.right: monActionsRow.left
                        anchors.rightMargin: 12 * root.unit
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 10 * root.unit
                        clip: true
                        Rectangle {
                            visible: monitorCard.isRunning && !monitorCard.isPaused
                            anchors.verticalCenter: parent.verticalCenter
                            width: 10 * root.unit
                            height: 10 * root.unit
                            radius: 5 * root.unit
                            color: Kit.Tokens.coronaColor
                        }
                        CardLine {
                            objectName: "monitorHeading"
                            anchors.verticalCenter: parent.verticalCenter
                            unit: root.unit
                            boardLine: true
                            text: root.mon?.heading ?? ""
                            size: 17
                            weight: Font.DemiBold
                            color: Kit.Tokens.textStrong
                        }
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            height: 24 * root.unit
                            width: doneBadgeText.width + 16 * root.unit
                            radius: 12 * root.unit
                            color: ThemeInk.successFill
                            CardLine {
                                id: doneBadgeText
                                objectName: "monitorDoneBadge"
                                anchors.centerIn: parent
                                unit: root.unit
                                boardLine: true
                                text: root.mon?.doneBadge ?? ""
                                size: 12
                                weight: Font.DemiBold
                                color: Kit.Tokens.success
                            }
                        }
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            height: 24 * root.unit
                            width: remBadgeText.width + 16 * root.unit
                            radius: 12 * root.unit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * root.unit
                            border.color: ThemeInk.hairline
                            CardLine {
                                id: remBadgeText
                                objectName: "monitorRemainingBadge"
                                anchors.centerIn: parent
                                unit: root.unit
                                boardLine: true
                                text: root.mon?.remainingBadge ?? ""
                                size: 12
                                color: ThemeInk.body
                            }
                        }
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            height: 24 * root.unit
                            width: wrkBadgeText.width + 16 * root.unit
                            radius: 12 * root.unit
                            color: ThemeInk.attentionFill
                            CardLine {
                                id: wrkBadgeText
                                objectName: "monitorWorkersBadge"
                                anchors.centerIn: parent
                                unit: root.unit
                                boardLine: true
                                text: root.mon?.workersLabel ?? ""
                                size: 12
                                weight: Font.DemiBold
                                color: Kit.Tokens.coronaColor
                            }
                        }
                        CardLine {
                            objectName: "monitorQuotaLine"
                            anchors.verticalCenter: parent.verticalCenter
                            unit: root.unit
                            boardLine: true
                            text: root.mon?.failedCountsLine ?? ""
                            size: 12
                            family: Kit.Tokens.faceCode
                            color: Kit.Tokens.muted
                        }
                    }
                    Row {
                        id: monActionsRow
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 8 * root.unit
                        Rectangle {
                            objectName: "monitorPauseBtn"
                            visible: monitorCard.isRunning
                            width: pauseBtnTxt.width + 22 * root.unit
                            height: 30 * root.unit
                            radius: 15 * root.unit
                            color: Kit.Tokens.inputSurface
                            border.width: (root.mon?.pauseFocused === true ? 2 : 1) * root.unit
                            border.color: root.mon?.pauseFocused === true ? Kit.Tokens.coronaColor : ThemeInk.pillBorder
                            CardLine {
                                id: pauseBtnTxt
                                objectName: "monitorPauseWords"
                                anchors.centerIn: parent
                                unit: root.unit
                                boardLine: true
                                text: root.mon?.pauseLabel ?? ""
                                size: 13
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
                            width: cancelBtnTxt.width + 22 * root.unit
                            height: 30 * root.unit
                            radius: 15 * root.unit
                            color: monitorCard.isRunning ? ThemeInk.errorFill : Kit.Tokens.inputSurface
                            border.width: (root.mon?.cancelFocused === true ? 2 : 1) * root.unit
                            border.color: root.mon?.cancelFocused === true ? Kit.Tokens.coronaColor : (monitorCard.isRunning ? ThemeInk.rose : ThemeInk.pillBorder)
                            CardLine {
                                id: cancelBtnTxt
                                objectName: "monitorCancelWords"
                                anchors.centerIn: parent
                                unit: root.unit
                                boardLine: true
                                text: root.mon?.cancelLabel ?? ""
                                size: 13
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
                    height: 18 * root.unit
                    CardLine {
                        objectName: "monitorCountsLine"
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - paceLineTxt.width - 16 * root.unit
                        unit: root.unit
                        boardLine: true
                        text: root.mon?.countsLine ?? ""
                        size: 13
                        color: ThemeInk.body
                        elide: Text.ElideRight
                    }
                    CardLine {
                        id: paceLineTxt
                        objectName: "monitorPaceLine"
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        unit: root.unit
                        boardLine: true
                        text: root.mon?.paceLine ?? ""
                        size: 13
                        family: Kit.Tokens.faceCode
                        color: Kit.Tokens.muted
                    }
                }
                CardLine {
                    objectName: "monitorWhyLine"
                    visible: (root.mon?.why ?? "").length > 0
                    width: parent.width
                    unit: root.unit
                    boardLine: true
                    text: root.mon?.why ?? ""
                    size: 13
                    weight: Font.DemiBold
                    color: ThemeInk.rose
                    elide: Text.ElideRight
                }
                Rectangle {
                    width: parent.width
                    height: 6 * root.unit
                    radius: 3 * root.unit
                    color: ThemeInk.track
                    Rectangle {
                        height: parent.height
                        width: parent.width * (root.mon?.fraction ?? 0)
                        radius: 3 * root.unit
                        color: Kit.Tokens.accent
                    }
                }
                Row {
                    id: workersRow
                    visible: (root.mon?.workers?.length ?? 0) > 0
                    width: parent.width
                    spacing: 10 * root.unit
                    readonly property int wCount: Math.max(1, root.mon?.workers?.length ?? 1)
                    readonly property real cardW: Math.floor((workersRow.width - (workersRow.wCount - 1) * 10 * root.unit) / workersRow.wCount)
                    Repeater {
                        model: root.mon?.workers ?? []
                        Rectangle {
                            id: wCard
                            required property var modelData
                            objectName: wCard.modelData.objectName ?? ""
                            width: Math.max(150 * root.unit, workersRow.cardW)
                            height: 52 * root.unit
                            radius: 12 * root.unit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * root.unit
                            border.color: (wCard.modelData.path ?? "") === root.tool.eclipseFocusedKey && (wCard.modelData.path ?? "").length > 0 ? Kit.Tokens.coronaColor : ThemeInk.hairline
                            clip: true
                            Row {
                                anchors.fill: parent
                                anchors.margins: 8 * root.unit
                                spacing: 8 * root.unit
                                Rectangle {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 30 * root.unit
                                    height: 20 * root.unit
                                    radius: 7 * root.unit
                                    color: ThemeInk.attentionFill
                                    CardLine {
                                        anchors.centerIn: parent
                                        unit: root.unit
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
                                    width: Math.max(70 * root.unit, parent.width - 74 * root.unit)
                                    spacing: 2 * root.unit
                                    CardLine {
                                        width: parent.width
                                        unit: root.unit
                                        boardLine: true
                                        text: wCard.modelData.titleLine ?? ""
                                        size: 12
                                        weight: Font.DemiBold
                                        color: Kit.Tokens.textStrong
                                        elide: Text.ElideRight
                                    }
                                    CardLine {
                                        width: parent.width
                                        unit: root.unit
                                        boardLine: true
                                        text: wCard.modelData.stage ?? ""
                                        size: 11
                                        color: Kit.Tokens.muted
                                        elide: Text.ElideRight
                                    }
                                }
                                CardLine {
                                    anchors.verticalCenter: parent.verticalCenter
                                    unit: root.unit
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
                                onClicked: if ((wCard.modelData.path ?? "").length > 0) root.tool.eclipseActCode(6, wCard.modelData.path)
                            }
                        }
                    }
                }
                Row {
                    visible: (root.mon?.recentLines?.length ?? 0) > 0
                    width: parent.width
                    spacing: 10 * root.unit
                    clip: true
                    Repeater {
                        model: root.mon?.recentLines ?? []
                        Rectangle {
                            id: recChip
                            required property string modelData
                            height: 22 * root.unit
                            width: recLine.width + 14 * root.unit
                            radius: 11 * root.unit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * root.unit
                            border.color: ThemeInk.hairline
                            CardLine {
                                id: recLine
                                anchors.centerIn: parent
                                unit: root.unit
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
    }

    // LEFT PANE: Vertical Systems (N) sidebar rail matching Pilot v2-tool-scraper.png.
    Rectangle {
        id: systemsRail
        objectName: "scraperSystemsRail"
        x: root.padX
        y: root.paneY
        width: root.railW
        height: root.paneH
        radius: 18 * root.unit
        color: Kit.Tokens.inputSurface
        border.width: 1 * root.unit
        border.color: ThemeInk.hairline
        Column {
            anchors.fill: parent
            anchors.margins: 12 * root.unit
            spacing: 8 * root.unit
            CardLine {
                objectName: "scraperSystemsHeading"
                width: parent.width
                unit: root.unit
                boardLine: true
                text: root.view?.systemsRailHeading ?? ""
                size: 12
                weight: Font.Bold
                spacing: 1.4
                color: Kit.Tokens.muted
            }
            Flickable {
                width: parent.width
                height: Math.max(40 * root.unit, parent.height - 26 * root.unit)
                contentWidth: width
                contentHeight: sysCol.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                Column {
                    id: sysCol
                    width: parent.width
                    spacing: 4 * root.unit
                    Repeater {
                        model: root.view?.filters ?? []
                        Rectangle {
                            id: sysRow
                            required property int index
                            required property var modelData
                            readonly property bool active: sysRow.modelData.active === true
                            readonly property bool focusedRow: root.tool.eclipseFocusedZone === 0 && root.tool.eclipseFilterIndex === sysRow.index
                            objectName: sysRow.modelData.objectName ?? ""
                            width: parent.width
                            height: 36 * root.unit
                            radius: 10 * root.unit
                            color: sysRow.active ? Kit.Tokens.accent : (sysRow.focusedRow ? Kit.Tokens.surfaceRaised : "transparent")
                            border.width: sysRow.focusedRow && !sysRow.active ? 1.5 * root.unit : 0
                            border.color: Kit.Tokens.coronaColor
                            CardLine {
                                objectName: sysRow.modelData.labelObjectName ?? ""
                                anchors.left: parent.left
                                anchors.leftMargin: 12 * root.unit
                                anchors.right: sysCount.left
                                anchors.rightMargin: 8 * root.unit
                                anchors.verticalCenter: parent.verticalCenter
                                unit: root.unit
                                boardLine: true
                                text: sysRow.modelData.label ?? ""
                                size: 15
                                weight: sysRow.active ? Font.DemiBold : Font.Normal
                                color: sysRow.active ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                elide: Text.ElideRight
                            }
                            CardLine {
                                id: sysCount
                                anchors.right: parent.right
                                anchors.rightMargin: 10 * root.unit
                                anchors.verticalCenter: parent.verticalCenter
                                unit: root.unit
                                boardLine: true
                                text: sysRow.modelData.railCount ?? ""
                                size: 12
                                family: Kit.Tokens.faceCode
                                weight: sysRow.active ? Font.Bold : Font.Normal
                                color: sysRow.active ? Kit.Tokens.overAccent : (sysRow.modelData.hasMissing === true ? Kit.Tokens.coronaColor : Kit.Tokens.muted)
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.tool.eclipseChooseFilter(sysRow.modelData.key ?? "")
                            }
                        }
                    }
                }
            }
        }
    }

    // MIDDLE PANE: Status filter strip, game rows table, and compact mark bar with Videos/Overwrite toggles.
    Rectangle {
        id: midPane
        objectName: "scraperMidPane"
        x: systemsRail.x + systemsRail.width + root.colGap
        y: root.paneY
        width: root.midW
        height: root.paneH
        radius: 18 * root.unit
        color: Qt.alpha(Kit.Tokens.surface, 0.76)
        border.width: 1 * root.unit
        border.color: ThemeInk.hairline

        Row {
            id: statusBar
            objectName: "scrapeStatusFilterBar"
            x: 14 * root.unit
            y: 12 * root.unit
            width: parent.width - 28 * root.unit
            height: 32 * root.unit
            spacing: 8 * root.unit
            Repeater {
                model: root.view?.statusFilters ?? []
                Rectangle {
                    id: sfPill
                    required property var modelData
                    objectName: sfPill.modelData.objectName ?? ""
                    height: 30 * root.unit
                    width: sfTxt.implicitWidth + 20 * root.unit
                    radius: 15 * root.unit
                    color: sfPill.modelData.active === true ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                    border.width: sfPill.modelData.active === true ? 0 : 1 * root.unit
                    border.color: ThemeInk.pillBorder
                    CardLine {
                        id: sfTxt
                        anchors.centerIn: parent
                        unit: root.unit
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

        ListView {
            id: scrapeGameList
            objectName: "scraperGameList"
            x: 14 * root.unit
            y: 52 * root.unit
            width: parent.width - 28 * root.unit
            height: Math.max(80 * root.unit, parent.height - 114 * root.unit)
            clip: true
            spacing: 6 * root.unit
            boundsBehavior: Flickable.StopAtBounds
            model: scrapeRowsModel
            delegate: Rectangle {
                id: gRow
                required property int index
                required property var model
                readonly property var itemData: gRow.model.item
                readonly property bool isFocused: root.tool.eclipseFocusedZone === 1 && root.focusedIndex === gRow.index
                readonly property bool isMarked: gRow.itemData.marked === true
                objectName: gRow.itemData.objectName ?? ""
                width: scrapeGameList.width
                height: 60 * root.unit
                radius: 12 * root.unit
                color: gRow.isFocused ? Qt.alpha(Kit.Tokens.accent, 0.14) : Kit.Tokens.inputSurface
                border.width: (gRow.isFocused ? 2 : 1) * root.unit
                border.color: gRow.isFocused ? Kit.Tokens.accent : ThemeInk.hairline

                Rectangle {
                    x: 12 * root.unit
                    anchors.verticalCenter: parent.verticalCenter
                    width: 20 * root.unit
                    height: 20 * root.unit
                    radius: 5 * root.unit
                    color: gRow.isMarked ? Kit.Tokens.accent : "transparent"
                    border.width: 1.5 * root.unit
                    border.color: gRow.isMarked ? Kit.Tokens.accent : ThemeInk.pillBorder
                    CardLine {
                        anchors.centerIn: parent
                        visible: gRow.isMarked
                        unit: root.unit
                        boardLine: true
                        text: gRow.itemData.markGlyph ?? ""
                        size: 13
                        weight: Font.Bold
                        color: Kit.Tokens.overAccent
                    }
                }

                Column {
                    x: 44 * root.unit
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.max(120 * root.unit, parent.width - 236 * root.unit)
                    spacing: 2 * root.unit
                    CardLine {
                        width: parent.width
                        unit: root.unit
                        boardLine: true
                        text: gRow.itemData.cells?.[0] ?? ""
                        size: 16
                        weight: Font.DemiBold
                        color: Kit.Tokens.textStrong
                        elide: Text.ElideRight
                    }
                    Row {
                        width: parent.width
                        spacing: 10 * root.unit
                        CardLine {
                            unit: root.unit
                            boardLine: true
                            text: gRow.itemData.cells?.[1] ?? ""
                            size: 13
                            color: Kit.Tokens.muted
                        }
                        CardLine {
                            width: Math.max(0, parent.width - 150 * root.unit)
                            unit: root.unit
                            boardLine: true
                            text: gRow.itemData.cells?.[3] ?? ""
                            size: 13
                            color: ThemeInk.dim
                            elide: Text.ElideRight
                        }
                    }
                }

                Rectangle {
                    id: mediaBadge
                    anchors.right: matchBtn.left
                    anchors.rightMargin: 8 * root.unit
                    anchors.verticalCenter: parent.verticalCenter
                    height: 24 * root.unit
                    width: mediaCountTxt.implicitWidth + 16 * root.unit
                    radius: 12 * root.unit
                    color: ThemeInk.successFill
                    CardLine {
                        id: mediaCountTxt
                        anchors.centerIn: parent
                        unit: root.unit
                        boardLine: true
                        text: gRow.itemData.cells?.[2] ?? ""
                        size: 12
                        family: Kit.Tokens.faceCode
                        weight: Font.DemiBold
                        color: Kit.Tokens.success
                    }
                }

                Rectangle {
                    id: matchBtn
                    visible: (gRow.itemData.rowActionLabel ?? "").length > 0
                    anchors.right: parent.right
                    anchors.rightMargin: 12 * root.unit
                    anchors.verticalCenter: parent.verticalCenter
                    width: matchTxt.implicitWidth + 20 * root.unit
                    height: 28 * root.unit
                    radius: 14 * root.unit
                    color: Kit.Tokens.surfaceRaised
                    border.width: 1 * root.unit
                    border.color: ThemeInk.pillBorder
                    CardLine {
                        id: matchTxt
                        anchors.centerIn: parent
                        unit: root.unit
                        boardLine: true
                        text: gRow.itemData.rowActionLabel ?? ""
                        size: 13
                        weight: Font.DemiBold
                        color: Kit.Tokens.textStrong
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.tool.eclipseActCode(gRow.itemData.rowActionCode ?? 12, gRow.itemData.key ?? "")
                    }
                }

                MouseArea {
                    anchors.left: parent.left
                    anchors.top: parent.top
                    anchors.bottom: parent.bottom
                    anchors.right: matchBtn.visible ? matchBtn.left : parent.right
                    onClicked: root.tool.eclipseActCode(3, gRow.itemData.key ?? "")
                    onDoubleClicked: root.tool.eclipseNav(4)
                }
            }
            CardLine {
                visible: scrapeRowsModel.count === 0
                anchors.centerIn: parent
                unit: root.unit
                boardLine: true
                text: root.view?.emptyMessage ?? ""
                size: 17
                color: Kit.Tokens.muted
            }
        }

        // Bottom mark summary bar with live Videos / Overwrite toggles.
        Rectangle {
            objectName: root.view?.markBarObjectName ?? ""
            x: 14 * root.unit
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 10 * root.unit
            width: parent.width - 28 * root.unit
            height: 44 * root.unit
            radius: 12 * root.unit
            color: Kit.Tokens.surfaceRaised
            border.width: 1 * root.unit
            border.color: ThemeInk.hairline
            CardLine {
                objectName: root.view?.markBarTextObjectName ?? ""
                anchors.left: parent.left
                anchors.leftMargin: 14 * root.unit
                anchors.right: togglesRow.left
                anchors.rightMargin: 12 * root.unit
                anchors.verticalCenter: parent.verticalCenter
                unit: root.unit
                boardLine: true
                text: root.view?.markBarText ?? ""
                size: 14
                color: Kit.Tokens.textStrong
                elide: Text.ElideRight
            }
            Row {
                id: togglesRow
                anchors.right: parent.right
                anchors.rightMargin: 10 * root.unit
                anchors.verticalCenter: parent.verticalCenter
                spacing: 8 * root.unit
                Repeater {
                    model: root.view?.toggles ?? []
                    Rectangle {
                        id: togBox
                        required property var modelData
                        objectName: togBox.modelData.objectName ?? ""
                        height: 30 * root.unit
                        width: togWords.implicitWidth + 22 * root.unit
                        radius: 15 * root.unit
                        color: togBox.modelData.on ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                        border.width: togBox.modelData.on ? 0 : 1.5 * root.unit
                        border.color: ThemeInk.pillBorder
                        CardLine {
                            id: togWords
                            objectName: togBox.modelData.labelObjectName ?? ""
                            anchors.centerIn: parent
                            unit: root.unit
                            boardLine: true
                            text: togBox.modelData.label ?? ""
                            size: 13
                            weight: togBox.modelData.on ? Font.DemiBold : Font.Normal
                            color: togBox.modelData.on ? Kit.Tokens.overAccent : Kit.Tokens.muted
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.tool.eclipseActCode(4, togBox.modelData.key ?? "")
                        }
                    }
                }
            }
        }
    }

    // RIGHT PANE: 3-tile media preview card + 3-tab Media & Rules / Account & Quota / Live Log inspector.
    Column {
        x: midPane.x + midPane.width + root.colGap
        y: root.paneY
        width: root.asideW
        height: root.paneH
        spacing: 12 * root.unit

        Rectangle {
            id: asidePreviewCard
            objectName: root.view?.asideObjectName ?? ""
            width: parent.width
            height: 280 * root.unit
            radius: 18 * root.unit
            color: Kit.Tokens.inputSurface
            border.width: 1 * root.unit
            border.color: ThemeInk.hairline
            Column {
                anchors.fill: parent
                anchors.margins: 16 * root.unit
                spacing: 8 * root.unit
                CardLine {
                    objectName: root.view?.asideTitleObjectName ?? ""
                    width: parent.width
                    unit: root.unit
                    boardLine: true
                    text: root.aside?.title ?? ""
                    size: 20
                    weight: Font.DemiBold
                    color: Kit.Tokens.textStrong
                    elide: Text.ElideRight
                }
                CardLine {
                    objectName: root.view?.asideSubObjectName ?? ""
                    width: parent.width
                    unit: root.unit
                    boardLine: true
                    text: root.aside?.subtitle ?? ""
                    size: 14
                    color: Kit.Tokens.muted
                    elide: Text.ElideRight
                }
                Row {
                    width: parent.width
                    spacing: 10 * root.unit
                    Repeater {
                        model: root.aside?.tiles ?? []
                        Column {
                            id: tileCol
                            required property var modelData
                            objectName: tileCol.modelData.objectName ?? ""
                            width: (parent.width - 20 * root.unit) / 3
                            spacing: 5 * root.unit
                            Rectangle {
                                objectName: tileCol.modelData.boxObjectName ?? ""
                                width: parent.width
                                height: 92 * root.unit
                                radius: 10 * root.unit
                                clip: true
                                color: tileCol.modelData.present ? ThemeInk.successFill : "transparent"
                                border.width: tileCol.modelData.present ? 0 : 1.5 * root.unit
                                border.color: ThemeInk.pillBorder
                                Kit.RoundPicture {
                                    anchors.fill: parent
                                    visible: tileCol.modelData.present && tileCol.modelData.isVideo !== true && (tileCol.modelData.source ?? "").length > 0
                                    source: tileCol.modelData.source ?? ""
                                    radius: 10 * root.unit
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
                                width: parent.width
                                unit: root.unit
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
                    spacing: 3 * root.unit
                    Repeater {
                        model: root.aside?.lines ?? []
                        CardLine {
                            id: aLine
                            required property var modelData
                            objectName: aLine.modelData.objectName ?? ""
                            width: parent.width
                            unit: root.unit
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
            readonly property int rightTabIndex: root.cfg?.rightTabIndex ?? 0
            width: parent.width
            height: Math.max(120 * root.unit, parent.height - asidePreviewCard.height - 12 * root.unit)
            radius: 18 * root.unit
            color: Kit.Tokens.inputSurface
            border.width: 1 * root.unit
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
                height: cp.pillHeight * root.unit
                width: cpWords.implicitWidth + 20 * root.unit
                radius: height / 2
                color: cp.on ? Kit.Tokens.accent : "transparent"
                border.width: (cp.focusedPill ? 2 : (cp.on ? 0 : 1.5)) * root.unit
                border.color: cp.focusedPill ? Kit.Tokens.coronaColor : ThemeInk.pillBorder
                CardLine {
                    id: cpWords
                    objectName: cp.labelObjectName
                    anchors.centerIn: parent
                    unit: root.unit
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
            }

            Flickable {
                anchors.fill: parent
                anchors.margins: 14 * root.unit
                contentWidth: width
                contentHeight: cfgCol.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                Column {
                    id: cfgCol
                    width: parent.width
                    spacing: 10 * root.unit

                    Rectangle {
                        objectName: "scrapeRightTabs"
                        width: parent.width
                        height: 34 * root.unit
                        radius: 17 * root.unit
                        color: Kit.Tokens.surfaceRaised
                        border.width: 1 * root.unit
                        border.color: ThemeInk.hairline
                        Row {
                            anchors.fill: parent
                            anchors.margins: 3 * root.unit
                            spacing: 4 * root.unit
                            Repeater {
                                model: root.cfg?.rightTabs ?? []
                                Rectangle {
                                    id: tabBtn
                                    required property var modelData
                                    objectName: tabBtn.modelData.name ?? ""
                                    width: Math.floor((parent.width - 8 * root.unit) / 3)
                                    height: parent.height
                                    radius: height / 2
                                    color: tabBtn.modelData.active === true ? Kit.Tokens.accent : "transparent"
                                    CardLine {
                                        anchors.centerIn: parent
                                        unit: root.unit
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

                    Column {
                        objectName: "scrapeMediaTabPanel"
                        visible: cfgCard.rightTabIndex === 0
                        width: parent.width
                        spacing: 9 * root.unit
                        CardLine {
                            objectName: "scrapeKindsSummary"
                            width: parent.width
                            unit: root.unit
                            boardLine: true
                            text: root.cfg?.kindsSummary ?? ""
                            size: 13
                            weight: Font.DemiBold
                            color: Kit.Tokens.textStrong
                        }
                        Flow {
                            width: parent.width
                            spacing: 6 * root.unit
                            Repeater {
                                model: root.cfg?.kinds ?? []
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
                            unit: root.unit
                            boardLine: true
                            text: root.cfg?.activeRulesHeading ?? ""
                            size: 12
                            weight: Font.DemiBold
                            spacing: 1.2
                            color: Kit.Tokens.muted
                        }
                        Flow {
                            objectName: "scrapeActiveRules"
                            width: parent.width
                            spacing: 6 * root.unit
                            Repeater {
                                model: root.cfg?.activeRules ?? []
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
                        spacing: 8 * root.unit
                        Flow {
                            width: parent.width
                            spacing: 8 * root.unit
                            Repeater {
                                model: root.cfg?.actions ?? []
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
                            unit: root.unit
                            boardLine: true
                            text: root.cfg?.accountSummary ?? ""
                            size: 14
                            color: ThemeInk.body
                            elide: Text.ElideRight
                        }
                        CardLine {
                            objectName: "scrapeQuotaLine"
                            width: parent.width
                            unit: root.unit
                            boardLine: true
                            text: root.cfg?.quotaLine ?? ""
                            size: 13
                            color: Kit.Tokens.muted
                            elide: Text.ElideRight
                        }
                        Rectangle {
                            width: parent.width
                            height: 6 * root.unit
                            radius: 3 * root.unit
                            color: ThemeInk.track
                            Rectangle {
                                height: parent.height
                                width: parent.width * Math.min(1, Math.max(0, (root.cfg?.quotaPct ?? 0) / 100))
                                radius: 3 * root.unit
                                color: Kit.Tokens.coronaColor
                            }
                        }
                        CardLine {
                            objectName: "scrapeNoteLine"
                            visible: (root.cfg?.note ?? "").length > 0
                            width: parent.width
                            unit: root.unit
                            boardLine: true
                            text: root.cfg?.note ?? ""
                            size: 13
                            color: Kit.Tokens.accent
                            wrapMode: Text.WordWrap
                        }
                    }

                    Column {
                        objectName: "scrapeLogTabPanel"
                        visible: cfgCard.rightTabIndex === 2
                        width: parent.width
                        spacing: 6 * root.unit
                        CardLine {
                            visible: (root.cfg?.liveLogCount ?? 0) === 0
                            width: parent.width
                            unit: root.unit
                            boardLine: true
                            text: root.cfg?.emptyLogNote ?? ""
                            size: 13
                            color: ThemeInk.dim
                            wrapMode: Text.WordWrap
                        }
                        Repeater {
                            model: root.cfg?.liveLog ?? []
                            Rectangle {
                                id: logEntry
                                required property var modelData
                                width: parent.width
                                height: 26 * root.unit
                                radius: 7 * root.unit
                                color: Kit.Tokens.surfaceRaised
                                Row {
                                    anchors.fill: parent
                                    anchors.leftMargin: 8 * root.unit
                                    anchors.rightMargin: 8 * root.unit
                                    spacing: 8 * root.unit
                                    CardLine {
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: root.unit
                                        boardLine: true
                                        text: logEntry.modelData.ts ?? ""
                                        size: 11
                                        family: Kit.Tokens.faceCode
                                        color: ThemeInk.dim
                                    }
                                    CardLine {
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: parent.width - 40 * root.unit
                                        unit: root.unit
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

    // Bottom help bar and selection counter.
    Item {
        objectName: root.view?.footerObjectName ?? ""
        x: root.padX
        y: root.height - 58 * root.unit
        width: root.fullW
        height: 40 * root.unit
        Kit.HelpBar {
            objectName: root.view?.helpObjectName ?? ""
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            controller: scrapeFrame.controller
            family: root.padFamily
            fitted: true
            ruled: false
            color: "transparent"
            labelColor: ThemeInk.body
            iconColor: Kit.Tokens.muted
            leadStyle: Kit.GlyphStyles.Filled
            leadColor: Kit.Tokens.accent
            entrySpacing: 30 * root.unit
            glyphGap: 10 * root.unit
            glyphSize: 32 * root.unit
            snapped: false
            model: RowsModel {
                rows: root.screenShown ? root.tool.eclipseHelp : ""
            }
            label: Component {
                CardLine {
                    objectName: "helpWords-" + text
                    unit: root.unit
                    boardLine: true
                    size: 19
                }
            }
            glyph: Component {
                CardGlyph {
                    unit: root.unit
                    side: 32
                    boxSide: 28
                    boxRadius: 8
                    boxPadding: 10
                    wordSize: 14
                    padding: 10
                    boxMenu: true
                    boxOptions: true
                    keyPairs: true
                    ink: ThemeInk.body
                    ring: Kit.Tokens.muted
                }
            }
        }
        CardLine {
            objectName: root.view?.counterObjectName ?? ""
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            unit: root.unit
            boardLine: true
            text: root.screenShown ? root.tool.eclipseCounter : ""
            size: 19
            color: Kit.Tokens.muted
        }
    }

    // Modal ScreenScraper login overlay.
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
                MouseArea { anchors.fill: parent }
            }
            Column {
                anchors.horizontalCenter: parent.horizontalCenter
                y: 120 * root.unit
                width: 1446 * root.unit
                spacing: 24 * root.unit
                CardLine {
                    objectName: "scrapeLoginTitle"
                    unit: root.unit
                    boardLine: true
                    text: root.cfg?.loginTitle ?? ""
                    size: 40
                    weight: Font.DemiBold
                    color: Kit.Tokens.text
                }
                CardLine {
                    unit: root.unit
                    boardLine: true
                    text: root.cfg?.loginPrompt ?? ""
                    size: 22
                    color: Kit.Tokens.muted
                }
                Rectangle {
                    width: parent.width
                    height: 96 * root.unit
                    radius: 48 * root.unit
                    color: Kit.Tokens.inputSurface
                    border.width: 2 * root.unit
                    border.color: Kit.Tokens.coronaColor
                    CardLine {
                        objectName: "scrapeLoginTyped"
                        x: 34 * root.unit
                        anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - 68 * root.unit
                        unit: root.unit
                        boardLine: true
                        text: root.tool.typingDisplay(loginTypist.text, root.cfg?.loginSecret === true)
                        size: 36
                        weight: Font.DemiBold
                        color: Kit.Tokens.text
                        elide: Text.ElideRight
                    }
                }
                EclipseKeyboard {
                    id: loginKeyboard
                    objectName: "scrapeLoginKeyboard"
                    unit: root.unit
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
                x: root.padX
                y: root.height - 74 * root.unit
                width: root.fullW
                height: 38 * root.unit
                EclipseBoardHelpBar {
                    objectName: "scrapeLoginHelp"
                    anchors.centerIn: parent
                    controller: scrapeLoginOverlay.controller
                    padFamily: root.padFamily
                    unit: root.unit
                    entriesJson: root.cfg?.loginHelp ?? ""
                }
            }
        }
    }
}
