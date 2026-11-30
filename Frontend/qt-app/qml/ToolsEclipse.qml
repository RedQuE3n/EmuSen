pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Unified Eclipse 2.0 Tools Hub: 2-pane row list with live status badges and right inspector + Quick Actions.
Kit.NormalizedCanvas {
    id: canvas
    objectName: "toolsCanvas"
    required property Screens screens
    required property LibraryModel library
    required property SettingsModel settings
    required property Clock clock
    required property int battery
    required property int padFamily
    required property bool splashShown
    property bool bigScreen: true

    readonly property real boardHeight: 1200
    readonly property real boardUnit: Kit.CanvasUnits.designHeight / canvas.boardHeight
    readonly property var view: JSON.parse(toolsModel.view)
    readonly property var cardsList: canvas.view.cards ?? []
    readonly property var focusedTool: {
        const idx = Math.max(0, Math.min(toolsModel.focused, canvas.cardsList.length - 1))
        return canvas.cardsList.length > 0 ? canvas.cardsList[idx] : null
    }
    readonly property real asideWidth: 424 * canvas.boardUnit
    readonly property real paneGap: 28 * canvas.boardUnit
    readonly property real listWidth: Math.max(480 * canvas.boardUnit, canvas.width - 192 * canvas.boardUnit - canvas.asideWidth - canvas.paneGap)

    // Under the quick menu the hub stays drawn and takes no input.
    readonly property bool underHomeCard: canvas.screens.shown === Screens.HomeCard && canvas.screens.homeCardOrigin === Screens.Tools
    visible: canvas.bigScreen && (canvas.screens.shown === Screens.Tools || canvas.underHomeCard)
    onVisibleChanged: {
        if (canvas.visible && canvas.library) canvas.library.ensureMetadata()
        if (canvas.visible) toolsModel.refresh()
        if (canvas.visible && !canvas.splashShown) canvas.focusActive()
    }
    signal focusActive()
    onFocusActive: mainFocus.forceActiveFocus()

    ToolsHubModel {
        id: toolsModel
        objectName: "toolsHubModel"
        library: canvas.library
        settings: canvas.settings
        screens: canvas.screens
    }

    Connections {
        target: canvas.library
        enabled: canvas.visible
        function onLoadingChanged() { toolsModel.refresh() }
        function onToolSummariesChanged() { toolsModel.refresh() }
        function onMetadataChanged() { toolsModel.refresh() }
    }
    Connections {
        target: canvas.settings
        enabled: canvas.visible
        function onReadyChanged() { toolsModel.refresh() }
        function onSaved() { toolsModel.refresh() }
    }

    Kit.Frame {
        id: frame
        objectName: "toolsFrame"
        anchors.fill: parent
        focus: !canvas.splashShown && canvas.visible && !canvas.underHomeCard
        form: Kit.Forms.BigScreen
        surfaceDrawn: false
        helpShown: false
        padFamily: canvas.padFamily
        controller.navigationShown: true
        controller.actionLines: canvas.view.actionLines ?? ""

        Connections {
            target: frame.controller
            function onBackDeclined() { canvas.screens.back() }
            function onActionInvoked(key) { toolsModel.handleAction(key) }
        }

        FocusScope {
            id: mainFocus
            x: -frame.safeX
            y: -frame.safeY
            width: canvas.width
            height: canvas.height
            enabled: !canvas.underHomeCard
            focus: true
            Keys.onPressed: (event) => event.accepted = toolsModel.handleKey(event.key)

            Rectangle {
                anchors.fill: parent
                color: Kit.Tokens.surface
            }

            Kit.Backdrop {
                objectName: "toolsBackdrop"
                anchors.fill: parent
                pixelScale: canvas.unit
            }

            EclipseLimbBackdrop {
                anchors.fill: parent
                unit: canvas.boardUnit
                pixelScale: canvas.unit
                accentOverride: ThemeInk.success
            }

            EclipseSectionHeader {
                unit: canvas.boardUnit
                navSections: canvas.view.navSections ?? []
                battery: canvas.battery
                clockText: canvas.clock.shortTime
                onSectionSelected: (key) => canvas.screens.openSection(key)
                onQuickMenuRequested: canvas.screens.home()
            }

            // Center-left Tools pane: heading + scrollable live-badge tool rows.
            Rectangle {
                id: listPane
                objectName: "toolsListPane"
                x: 96 * canvas.boardUnit
                y: 164 * canvas.boardUnit
                width: canvas.listWidth
                height: canvas.height - 266 * canvas.boardUnit
                radius: 24 * canvas.boardUnit
                color: Qt.rgba(12 / 255, 14 / 255, 24 / 255, 0.84)
                border.width: 1 * canvas.boardUnit
                border.color: ThemeInk.hairline

                Column {
                    id: paneHead
                    x: 28 * canvas.boardUnit
                    y: 22 * canvas.boardUnit
                    width: listPane.width - 56 * canvas.boardUnit
                    spacing: 4 * canvas.boardUnit

                    CardLine {
                        objectName: "toolsHeading"
                        unit: canvas.boardUnit
                        boardLine: true
                        text: canvas.view.title ?? ""
                        size: 38
                        weight: Font.DemiBold
                        color: Kit.Tokens.text
                    }
                    CardLine {
                        objectName: "toolsSubtitle"
                        unit: canvas.boardUnit
                        boardLine: true
                        width: parent.width
                        elide: Text.ElideRight
                        text: canvas.view.subtitle ?? ""
                        size: 17
                        color: Kit.Tokens.muted
                    }
                }

                Flickable {
                    id: toolsFlick
                    x: 20 * canvas.boardUnit
                    y: paneHead.y + paneHead.height + 16 * canvas.boardUnit
                    width: listPane.width - 40 * canvas.boardUnit
                    height: listPane.height - y - 20 * canvas.boardUnit
                    clip: true
                    interactive: true
                    boundsBehavior: Flickable.StopAtBounds
                    contentWidth: toolsFlick.width
                    contentHeight: toolsCol.height + 16 * canvas.boardUnit
                    contentY: {
                        const rowStep = 84 * canvas.boardUnit
                        const targetTop = toolsModel.focused * rowStep
                        const maxScroll = Math.max(0, toolsFlick.contentHeight - toolsFlick.height)
                        return Math.max(0, Math.min(maxScroll, targetTop - toolsFlick.height / 2 + rowStep / 2))
                    }

                    Column {
                        id: toolsCol
                        objectName: "toolsGrid"
                        x: 8 * canvas.boardUnit
                        y: 8 * canvas.boardUnit
                        width: toolsFlick.width - 16 * canvas.boardUnit
                        spacing: 10 * canvas.boardUnit

                        Repeater {
                            model: canvas.cardsList
                            Item {
                                id: card
                                required property int index
                                required property var modelData
                                readonly property bool focusedCard: toolsModel.focused === card.index
                                readonly property int toneId: card.modelData.badgeToneId ?? 0

                                objectName: card.modelData.objectName ?? ""
                                width: toolsCol.width
                                height: 74 * canvas.boardUnit

                                Kit.FocusRing {
                                    objectName: "toolCardRing." + card.index
                                    anchors.fill: parent
                                    visible: card.focusedCard
                                    radius: 16 * canvas.boardUnit
                                    gap: 3 * canvas.boardUnit
                                    thickness: 3 * canvas.boardUnit
                                    glowColor: ThemeInk.glowMid
                                    glowBlur: 32 * canvas.boardUnit
                                    glowSpread: 6 * canvas.boardUnit
                                    pixelScale: canvas.unit
                                }

                                Rectangle {
                                    objectName: "toolCardBg." + card.index
                                    anchors.fill: parent
                                    radius: 16 * canvas.boardUnit
                                    color: card.focusedCard ? Kit.Tokens.surfaceRaised : ThemeInk.rowSurface
                                    border.width: card.focusedCard ? 0 : 1 * canvas.boardUnit
                                    border.color: ThemeInk.hairline
                                }

                                Rectangle {
                                    id: iconBox
                                    objectName: "toolIconDisc." + card.index
                                    x: 16 * canvas.boardUnit
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 44 * canvas.boardUnit
                                    height: 44 * canvas.boardUnit
                                    radius: 12 * canvas.boardUnit
                                    color: Qt.rgba(1, 1, 1, 0.05)
                                    border.width: 1 * canvas.boardUnit
                                    border.color: ThemeInk.hairline

                                    Item {
                                        anchors.centerIn: parent
                                        width: 24 * canvas.boardUnit
                                        height: 24 * canvas.boardUnit
                                        Shape {
                                            width: 24
                                            height: 24
                                            scale: canvas.boardUnit
                                            transformOrigin: Item.TopLeft
                                            preferredRendererType: Shape.CurveRenderer
                                            ShapePath {
                                                fillColor: "transparent"
                                                strokeColor: Kit.Tokens.coronaColor
                                                strokeWidth: 1.7
                                                capStyle: ShapePath.RoundCap
                                                joinStyle: ShapePath.RoundJoin
                                                PathSvg { path: card.modelData.icon ?? "" }
                                            }
                                        }
                                    }
                                }

                                Row {
                                    id: rightCluster
                                    anchors.right: parent.right
                                    anchors.rightMargin: 18 * canvas.boardUnit
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 12 * canvas.boardUnit

                                    Rectangle {
                                        visible: (card.modelData.badge ?? "").length > 0
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: badgeLabel.implicitWidth + 22 * canvas.boardUnit
                                        height: 30 * canvas.boardUnit
                                        radius: 15 * canvas.boardUnit
                                        color: card.toneId === 1 ? ThemeInk.attentionFill : (card.toneId === 2 ? Kit.Tokens.accent : (card.toneId === 3 ? ThemeInk.successFill : (card.toneId === 4 ? ThemeInk.rose : Qt.rgba(1, 1, 1, 0.08))))

                                        CardLine {
                                            id: badgeLabel
                                            objectName: card.modelData.badgeName ?? ""
                                            anchors.centerIn: parent
                                            unit: canvas.boardUnit
                                            boardLine: true
                                            text: card.modelData.badge ?? ""
                                            size: 14
                                            weight: Font.Bold
                                            color: card.toneId === 1 ? ThemeInk.attention : ((card.toneId === 2 || card.toneId === 4) ? Kit.Tokens.overAccent : (card.toneId === 3 ? ThemeInk.success : Kit.Tokens.text))
                                        }
                                    }

                                    CardLine {
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.view.chevron ?? ""
                                        size: 22
                                        weight: Font.DemiBold
                                        color: Kit.Tokens.coronaColor
                                    }
                                }

                                Column {
                                    anchors.left: iconBox.right
                                    anchors.leftMargin: 16 * canvas.boardUnit
                                    anchors.right: rightCluster.left
                                    anchors.rightMargin: 14 * canvas.boardUnit
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 3 * canvas.boardUnit

                                    CardLine {
                                        objectName: "toolCardTitle." + card.index
                                        width: parent.width
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: card.modelData.name ?? ""
                                        size: 21
                                        weight: Font.DemiBold
                                        color: Kit.Tokens.text
                                        elide: Text.ElideRight
                                    }

                                    CardLine {
                                        objectName: "toolCardLine." + card.index
                                        width: parent.width
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: card.modelData.line ?? ""
                                        size: 15
                                        color: Kit.Tokens.muted
                                        elide: Text.ElideRight
                                    }
                                }

                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        toolsModel.focused = card.index
                                        toolsModel.openTool(card.index)
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Right inspector aside: focused tool summary, Open CTA, and Quick Actions.
            Rectangle {
                id: asidePane
                objectName: "toolsAsidePane"
                x: listPane.x + listPane.width + canvas.paneGap
                y: listPane.y
                width: canvas.asideWidth
                height: listPane.height
                radius: 24 * canvas.boardUnit
                color: Qt.rgba(12 / 255, 14 / 255, 24 / 255, 0.84)
                border.width: 1 * canvas.boardUnit
                border.color: ThemeInk.hairline

                Column {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 24 * canvas.boardUnit
                    spacing: 14 * canvas.boardUnit

                    Rectangle {
                        readonly property int toneId: canvas.focusedTool?.badgeToneId ?? 0
                        visible: (canvas.focusedTool?.badge ?? "").length > 0
                        width: asideBadge.implicitWidth + 24 * canvas.boardUnit
                        height: 32 * canvas.boardUnit
                        radius: 16 * canvas.boardUnit
                        color: toneId === 1 ? ThemeInk.attentionFill : (toneId === 2 ? Kit.Tokens.accent : (toneId === 3 ? ThemeInk.successFill : (toneId === 4 ? ThemeInk.rose : Qt.rgba(1, 1, 1, 0.08))))

                        CardLine {
                            id: asideBadge
                            objectName: "toolsAsideBadge"
                            anchors.centerIn: parent
                            unit: canvas.boardUnit
                            boardLine: true
                            text: canvas.focusedTool?.badge ?? ""
                            size: 14
                            weight: Font.Bold
                            color: parent.toneId === 1 ? ThemeInk.attention : ((parent.toneId === 2 || parent.toneId === 4) ? Kit.Tokens.overAccent : (parent.toneId === 3 ? ThemeInk.success : Kit.Tokens.text))
                        }
                    }

                    CardLine {
                        objectName: "toolsAsideTitle"
                        width: parent.width
                        unit: canvas.boardUnit
                        text: canvas.focusedTool?.name ?? ""
                        size: 28
                        weight: Font.DemiBold
                        color: Kit.Tokens.text
                        wrapMode: Text.WordWrap
                    }

                    CardLine {
                        objectName: "toolsAsideSummary"
                        width: parent.width
                        unit: canvas.boardUnit
                        text: canvas.focusedTool?.line ?? ""
                        size: 17
                        color: ThemeInk.body
                        wrapMode: Text.WordWrap
                        lineHeight: 1.45
                        lineHeightMode: Text.ProportionalHeight
                    }

                    Rectangle {
                        visible: (canvas.focusedTool?.foot ?? "").length > 0
                        width: parent.width
                        height: 44 * canvas.boardUnit
                        radius: 12 * canvas.boardUnit
                        color: Kit.Tokens.surfaceRaised
                        border.width: 1 * canvas.boardUnit
                        border.color: ThemeInk.hairline

                        CardLine {
                            objectName: "toolsAsideFoot"
                            anchors.verticalCenter: parent.verticalCenter
                            x: 14 * canvas.boardUnit
                            width: parent.width - 28 * canvas.boardUnit
                            unit: canvas.boardUnit
                            boardLine: true
                            elide: Text.ElideRight
                            text: canvas.focusedTool?.foot ?? ""
                            size: 15
                            color: Kit.Tokens.muted
                        }
                    }

                    Rectangle {
                        objectName: "toolsOpenCta"
                        width: parent.width
                        height: 50 * canvas.boardUnit
                        radius: 25 * canvas.boardUnit
                        color: Kit.Tokens.accent

                        CardLine {
                            anchors.centerIn: parent
                            unit: canvas.boardUnit
                            boardLine: true
                            text: canvas.focusedTool?.openLabel ?? ""
                            size: 18
                            weight: Font.DemiBold
                            color: Kit.Tokens.overAccent
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: toolsModel.openTool(toolsModel.focused)
                        }
                    }
                }

                Column {
                    objectName: "toolsQuickActionsPane"
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    anchors.margins: 24 * canvas.boardUnit
                    spacing: 10 * canvas.boardUnit

                    Rectangle {
                        width: parent.width
                        height: 1 * canvas.boardUnit
                        color: ThemeInk.hairline
                    }

                    CardLine {
                        unit: canvas.boardUnit
                        boardLine: true
                        text: canvas.view.quickActionsHeading ?? ""
                        size: 14
                        weight: Font.Bold
                        color: Kit.Tokens.muted
                    }

                    Repeater {
                        model: canvas.view.quickActions ?? []
                        Rectangle {
                            id: qa
                            required property int index
                            required property var modelData
                            objectName: "toolsHubQuickAction." + qa.index
                            width: parent.width
                            height: 46 * canvas.boardUnit
                            radius: 23 * canvas.boardUnit
                            color: qaHover.hovered ? Kit.Tokens.surfaceRaised : ThemeInk.rowSurface
                            border.width: 1 * canvas.boardUnit
                            border.color: qaHover.hovered ? Kit.Tokens.accent : ThemeInk.hairline

                            HoverHandler {
                                id: qaHover
                                cursorShape: Qt.PointingHandCursor
                            }

                            CardLine {
                                anchors.centerIn: parent
                                unit: canvas.boardUnit
                                boardLine: true
                                text: qa.modelData.label ?? ""
                                size: 16
                                weight: Font.DemiBold
                                color: Kit.Tokens.text
                            }

                            MouseArea {
                                anchors.fill: parent
                                onClicked: toolsModel.quickAction(qa.modelData.key ?? "")
                            }
                        }
                    }
                }
            }

            Item {
                objectName: "toolsFooter"
                x: 96 * canvas.boardUnit
                y: canvas.height - 78 * canvas.boardUnit
                width: canvas.width - 192 * canvas.boardUnit
                height: 38 * canvas.boardUnit

                EclipseBoardHelpBar {
                    objectName: "toolsHelp"
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    controller: frame.controller
                    padFamily: canvas.padFamily
                    unit: canvas.boardUnit
                    entriesJson: toolsModel.footerHelp
                }
            }
        }
    }
}
