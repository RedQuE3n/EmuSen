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
        sourceComponent: ScraperEclipseMonitorCard {
            anchors.fill: parent
            host: root
        }
    }

    ScraperEclipseListPane {
        anchors.fill: parent
        host: root
        rowsModel: scrapeRowsModel
    }

    ScraperEclipseAside {
        host: root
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
