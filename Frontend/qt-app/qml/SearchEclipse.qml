pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Pilot Eclipse Instant Search modal: centered 1360px two-column card with input + compact OSK left and system chips + vertical results right.
Item {
    id: root
    required property Screens screens
    required property GameModel games
    required property Kit.KeyboardModel typist
    property LibraryModel library: null
    required property int padFamily
    required property bool splashShown
    readonly property real boardHeight: 1200
    property real unit: Kit.CanvasUnits.designHeight / root.boardHeight
    property real pixelScale: 1
    readonly property bool onKeys: root.screens.shown === Screens.Search || (root.screens.shown === Screens.HomeCard && root.screens.homeCardOrigin === Screens.Search)
    readonly property string layouts: searchModel.layouts
    readonly property var view: JSON.parse(searchModel.view)

    SearchEclipseModel {
        id: searchModel
        objectName: "searchEclipseModel"
        library: root.library
        games: root.games
        screens: root.screens
        query: root.typist.text
        onKeys: root.onKeys
    }

    Connections {
        target: root.games
        function onRevisionChanged() { searchModel.refresh() }
    }
    Connections {
        target: root.library
        function onLoadingChanged() { searchModel.refresh() }
    }
    Connections {
        target: root.library
        function onMetadataChanged() { searchModel.refresh() }
    }

    onVisibleChanged: {
        if (root.visible && root.library) root.library.ensureMetadata()
        if (root.focus && root.visible && !root.splashShown) (root.onKeys ? keyboard : resultsScope).forceActiveFocus()
    }
    onFocusChanged: if (root.focus && root.visible && !root.splashShown) (root.onKeys ? keyboard : resultsScope).forceActiveFocus()
    onOnKeysChanged: if (root.focus && root.visible && !root.splashShown) (root.onKeys ? keyboard : resultsScope).forceActiveFocus()

    Kit.Frame {
        id: frame
        objectName: "searchEclipseFrame"
        anchors.fill: parent
        focus: true
        form: Kit.Forms.BigScreen
        surfaceDrawn: false
        helpShown: false
        padFamily: root.padFamily
        controller.navigationShown: false
        controller.actionLines: root.view.actionLines ?? ""

        Connections {
            target: frame.controller
            function onActionInvoked(key) { root.typist.act(key) }
        }
        Connections {
            target: frame.controller
            function onActionInvoked(key) { searchModel.handleAction(key) }
        }

        FocusScope {
            id: rootFocus
            x: -frame.safeX
            y: -frame.safeY
            width: root.width
            height: root.height
            focus: true

            Rectangle {
                anchors.fill: parent
                color: ThemeInk.scrimDialog
            }

            Kit.Backdrop {
                objectName: "searchBackdrop"
                anchors.fill: parent
                pixelScale: root.pixelScale
                fields: [
                    Kit.BackdropField {
                        x: 500 * root.unit
                        y: -420 * root.unit
                        width: 1000 * root.unit
                        height: Kit.CanvasUnits.designHeight * root.unit
                        color: ThemeInk.backdropHalo
                        blur: 150 * root.unit
                        opacity: 0.32
                    }
                ]
            }

            Item {
                id: modalWrap
                objectName: "searchModal"
                width: Math.min(1360 * root.unit, rootFocus.width * 0.92)
                height: Math.min(820 * root.unit, rootFocus.height - 96 * root.unit)
                anchors.centerIn: parent

                Kit.Glow {
                    anchors.fill: modalCard
                    radius: modalCard.radius
                    color: ThemeInk.shadowHeavy
                    blur: 60 * root.unit
                    offsetY: 20 * root.unit
                    pixelScale: root.pixelScale
                }

                Rectangle {
                    id: modalCard
                    anchors.fill: parent
                    radius: 24 * root.unit
                    color: Qt.alpha(Kit.Tokens.surface, 0.96)
                    border.width: Math.max(1, 1 * root.unit)
                    border.color: ThemeInk.hairline
                }

                Item {
                    id: modalInner
                    anchors.fill: parent
                    anchors.margins: 28 * root.unit

                    // Modal header: INSTANT SEARCH badge + title + right toggle/close pills.
                    Item {
                        id: headerRow
                        anchors.top: parent.top
                        anchors.left: parent.left
                        anchors.right: parent.right
                        height: 68 * root.unit

                        Column {
                            anchors.left: parent.left
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 6 * root.unit

                            Rectangle {
                                width: eyebrowText.implicitWidth + 20 * root.unit
                                height: 24 * root.unit
                                radius: height / 2
                                color: Qt.alpha(ThemeInk.corona, 0.16)
                                border.width: Math.max(1, 1 * root.unit)
                                border.color: Qt.alpha(ThemeInk.corona, 0.42)

                                CardLine {
                                    id: eyebrowText
                                    anchors.centerIn: parent
                                    unit: root.unit
                                    boardLine: true
                                    text: root.view.eyebrow ?? ""
                                    size: 13
                                    weight: Font.Bold
                                    color: ThemeInk.corona
                                }
                            }

                            CardLine {
                                objectName: "searchHeading"
                                unit: root.unit
                                boardLine: true
                                text: root.view.heading ?? ""
                                size: 28
                                weight: Font.DemiBold
                                color: ThemeInk.body
                            }
                        }

                        Row {
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 12 * root.unit

                            CardLine {
                                anchors.verticalCenter: parent.verticalCenter
                                unit: root.unit
                                boardLine: true
                                text: root.view.toggleHint ?? ""
                                size: 15
                                color: ThemeInk.dim
                            }

                            Rectangle {
                                objectName: "searchCloseBtn"
                                anchors.verticalCenter: parent.verticalCenter
                                width: closeRow.implicitWidth + 28 * root.unit
                                height: 40 * root.unit
                                radius: height / 2
                                color: Kit.Tokens.surfaceRaised
                                border.width: Math.max(1, 1 * root.unit)
                                border.color: ThemeInk.hairline

                                Row {
                                    id: closeRow
                                    anchors.centerIn: parent
                                    spacing: 8 * root.unit
                                    CardGlyph {
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: root.unit
                                        family: root.padFamily
                                        button: Kit.Pad.Back
                                        side: 24
                                        letterSize: 12
                                        lead: false
                                        ring: Kit.Tokens.muted
                                        ink: Kit.Tokens.text
                                    }
                                    CardLine {
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: root.unit
                                        boardLine: true
                                        text: root.view.closeLabel ?? ""
                                        size: 16
                                        weight: Font.Medium
                                        color: Kit.Tokens.text
                                    }
                                }

                                TapHandler {
                                    onTapped: root.screens.back()
                                }
                            }
                        }
                    }

                    // Two-column body: 1.1fr left (input + compact OSK), 1fr right (system chips + vertical results).
                    Item {
                        id: columnsBody
                        anchors.top: headerRow.bottom
                        anchors.topMargin: 18 * root.unit
                        anchors.bottom: footerBar.top
                        anchors.bottomMargin: 14 * root.unit
                        anchors.left: parent.left
                        anchors.right: parent.right

                        readonly property real colGap: 26 * root.unit
                        readonly property real leftW: (width - colGap) * 0.525
                        readonly property real rightW: width - colGap - leftW

                        // Left column: search input pill + compact 4-row keyboard.
                        Column {
                            id: leftCol
                            x: 0
                            y: 0
                            width: columnsBody.leftW
                            spacing: 16 * root.unit

                            Item {
                                id: inputPill
                                objectName: "searchInput"
                                width: parent.width
                                height: 64 * root.unit

                                Kit.FocusRing {
                                    objectName: "searchInputRing"
                                    anchors.fill: parent
                                    visible: root.onKeys
                                    radius: 16 * root.unit
                                    gap: 2 * root.unit
                                    thickness: 2.5 * root.unit
                                    glowColor: ThemeInk.glowRing
                                    glowBlur: 24 * root.unit
                                    glowSpread: 4 * root.unit
                                    pixelScale: root.pixelScale
                                }

                                Rectangle {
                                    objectName: "searchInputBg"
                                    anchors.fill: parent
                                    radius: 16 * root.unit
                                    color: Kit.Tokens.inputSurface
                                    border.width: Math.max(1, 2 * root.unit)
                                    border.color: root.onKeys ? ThemeInk.corona : ThemeInk.hairline
                                }

                                Item {
                                    id: magnifierBox
                                    x: 18 * root.unit
                                    y: (parent.height - height) / 2
                                    width: 26 * root.unit
                                    height: 26 * root.unit
                                    Shape {
                                        width: 24
                                        height: 24
                                        scale: parent.width / 24
                                        transformOrigin: Item.TopLeft
                                        preferredRendererType: Shape.CurveRenderer
                                        ShapePath {
                                            fillColor: "transparent"
                                            strokeColor: Kit.Tokens.accent
                                            strokeWidth: 2
                                            capStyle: ShapePath.RoundCap
                                            PathSvg { path: root.view.magnifierIcon ?? "" }
                                        }
                                    }
                                }

                                CardLine {
                                    id: queryText
                                    objectName: "searchQueryText"
                                    x: 56 * root.unit
                                    y: (parent.height - height) / 2
                                    width: Math.max(0, countLabel.x - x - 14 * root.unit)
                                    unit: root.unit
                                    boardLine: true
                                    text: root.typist.text.length > 0 ? root.typist.text : (root.view.placeholder ?? "")
                                    size: 26
                                    weight: Font.DemiBold
                                    color: root.typist.text.length > 0 ? Kit.Tokens.text : Kit.Tokens.muted
                                    elide: Text.ElideRight
                                }

                                CardLine {
                                    id: countLabel
                                    objectName: "searchCount"
                                    anchors.right: parent.right
                                    anchors.rightMargin: 18 * root.unit
                                    y: (parent.height - height) / 2
                                    unit: root.unit
                                    boardLine: true
                                    text: root.view.countLine ?? ""
                                    size: 16
                                    weight: Font.Normal
                                    color: Kit.Tokens.muted
                                }

                                TapHandler {
                                    onTapped: if (!root.onKeys) root.screens.keysFocused(true)
                                }
                            }

                            EclipseKeyboard {
                                id: keyboard
                                width: parent.width
                                compact: true
                                unit: root.unit
                                pixelScale: root.pixelScale
                                typist: root.typist
                                focus: root.onKeys
                                activeFocusOnKeys: root.onKeys && !root.splashShown
                                eraseIcon: root.view.eraseIcon ?? ""
                                keyPrefix: root.view.keyPrefix ?? ""
                                keyRingPrefix: root.view.keyRingPrefix ?? ""
                                keyBgPrefix: root.view.keyBgPrefix ?? ""
                                keyTextPrefix: root.view.keyTextPrefix ?? ""
                            }

                            CardLine {
                                objectName: "searchNote"
                                visible: (root.view.note ?? "").length > 0
                                width: parent.width
                                unit: root.unit
                                boardLine: true
                                text: root.view.note ?? ""
                                size: 15
                                weight: Font.Normal
                                color: Kit.Tokens.muted
                                elide: Text.ElideRight
                            }
                        }

                        // Right column: system filter chips + vertical matching game list.
                        Item {
                            id: rightCol
                            x: columnsBody.leftW + columnsBody.colGap
                            y: 0
                            width: columnsBody.rightW
                            height: columnsBody.height

                            Flow {
                                id: chipsFlow
                                objectName: "searchSystemChips"
                                anchors.top: parent.top
                                anchors.left: parent.left
                                anchors.right: parent.right
                                spacing: 8 * root.unit

                                Repeater {
                                    model: root.view.systemChips ?? []
                                    Rectangle {
                                        id: sysChip
                                        required property var modelData
                                        objectName: sysChip.modelData.objectName ?? ""
                                        width: chipTxt.implicitWidth + 22 * root.unit
                                        height: 30 * root.unit
                                        radius: height / 2
                                        color: sysChip.modelData.active ? Kit.Tokens.accent : Kit.Tokens.surfaceRaised
                                        border.width: Math.max(1, 1 * root.unit)
                                        border.color: sysChip.modelData.active ? Kit.Tokens.accent : ThemeInk.hairline

                                        CardLine {
                                            id: chipTxt
                                            anchors.centerIn: parent
                                            unit: root.unit
                                            boardLine: true
                                            text: sysChip.modelData.label ?? ""
                                            size: 14
                                            weight: sysChip.modelData.active ? Font.DemiBold : Font.Normal
                                            color: sysChip.modelData.active ? Kit.Tokens.overAccent : ThemeInk.body
                                        }

                                        TapHandler {
                                            onTapped: searchModel.setSystemFilter(sysChip.modelData.id ?? "")
                                        }
                                    }
                                }
                            }

                            FocusScope {
                                id: resultsScope
                                focus: !root.onKeys
                                anchors.top: chipsFlow.bottom
                                anchors.topMargin: 12 * root.unit
                                anchors.bottom: parent.bottom
                                anchors.left: parent.left
                                anchors.right: parent.right
                                Keys.onPressed: (event) => event.accepted = searchModel.handleResultKey(event.key)

                                ListView {
                                    id: resultsList
                                    objectName: "searchResults"
                                    anchors.fill: parent
                                    clip: true
                                    spacing: 10 * root.unit
                                    interactive: resultsList.contentHeight > resultsList.height
                                    model: root.view.cards ?? []
                                    currentIndex: searchModel.focusedResult

                                    delegate: Item {
                                        id: card
                                        required property int index
                                        required property var modelData
                                        readonly property bool focusedCard: !root.onKeys && searchModel.focusedResult === card.index

                                        objectName: card.modelData.objectName ?? ""
                                        width: resultsList.width
                                        height: 76 * root.unit

                                        Kit.FocusRing {
                                            objectName: "searchResultRing." + card.index
                                            anchors.fill: parent
                                            visible: card.focusedCard
                                            radius: 14 * root.unit
                                            gap: 2 * root.unit
                                            thickness: 2.5 * root.unit
                                            glowColor: ThemeInk.glowMid
                                            glowBlur: 22 * root.unit
                                            glowSpread: 4 * root.unit
                                            pixelScale: root.pixelScale
                                        }

                                        Rectangle {
                                            objectName: "searchResultBg." + card.index
                                            anchors.fill: parent
                                            radius: 14 * root.unit
                                            color: card.focusedCard ? Qt.alpha(ThemeInk.corona, 0.14) : Kit.Tokens.inputSurface
                                            border.width: Math.max(1, 1 * root.unit)
                                            border.color: card.focusedCard ? ThemeInk.corona : ThemeInk.hairline
                                        }

                                        EclipseArtPlate {
                                            objectName: "searchResultArt." + card.index
                                            x: 10 * root.unit
                                            y: 10 * root.unit
                                            width: 44 * root.unit
                                            height: 56 * root.unit
                                            radius: 7
                                            unit: root.unit
                                            pixelScale: root.pixelScale
                                            cover: card.modelData.cover ?? ""
                                            swatch: card.modelData
                                        }

                                        Column {
                                            x: 68 * root.unit
                                            anchors.verticalCenter: parent.verticalCenter
                                            width: Math.max(0, card.width - 122 * root.unit)
                                            spacing: 4 * root.unit

                                            CardLine {
                                                objectName: "searchResultTitle." + card.index
                                                width: parent.width
                                                unit: root.unit
                                                boardLine: true
                                                text: card.modelData.title ?? ""
                                                size: 19
                                                weight: Font.DemiBold
                                                color: Kit.Tokens.text
                                                elide: Text.ElideRight
                                            }

                                            CardLine {
                                                objectName: "searchResultMeta." + card.index
                                                width: parent.width
                                                unit: root.unit
                                                boardLine: true
                                                text: card.modelData.subtitle ?? ""
                                                size: 14
                                                weight: Font.Normal
                                                color: Kit.Tokens.muted
                                                elide: Text.ElideRight
                                            }
                                        }

                                        CardGlyph {
                                            anchors.right: parent.right
                                            anchors.rightMargin: 14 * root.unit
                                            anchors.verticalCenter: parent.verticalCenter
                                            visible: card.focusedCard
                                            unit: root.unit
                                            family: root.padFamily
                                            button: Kit.Pad.Accept
                                            side: 28
                                            letterSize: 13
                                            lead: true
                                            leads: true
                                            leadFill: Kit.Tokens.accent
                                            leadInk: Kit.Tokens.overAccent
                                        }

                                        TapHandler {
                                            onTapped: {
                                                searchModel.focusedResult = card.index
                                                root.screens.openGame(card.modelData.path ?? "")
                                            }
                                        }
                                    }
                                }

                                Rectangle {
                                    objectName: "searchEmptyGames"
                                    visible: resultsList.count === 0
                                    anchors.top: parent.top
                                    anchors.left: parent.left
                                    anchors.right: parent.right
                                    height: 112 * root.unit
                                    radius: 14 * root.unit
                                    color: "transparent"
                                    border.width: Math.max(1, 1 * root.unit)
                                    border.color: ThemeInk.hairline

                                    CardLine {
                                        anchors.centerIn: parent
                                        unit: root.unit
                                        boardLine: true
                                        text: root.view.emptyLine ?? ""
                                        size: 17
                                        weight: Font.Normal
                                        color: Kit.Tokens.muted
                                    }
                                }
                            }
                        }
                    }

                    // Modal footer help strip.
                    Item {
                        id: footerBar
                        objectName: "searchFooter"
                        anchors.bottom: parent.bottom
                        anchors.left: parent.left
                        anchors.right: parent.right
                        height: 36 * root.unit

                        EclipseBoardHelpBar {
                            objectName: "searchHelp"
                            anchors.horizontalCenter: parent.horizontalCenter
                            anchors.verticalCenter: parent.verticalCenter
                            controller: frame.controller
                            padFamily: root.padFamily
                            unit: root.unit
                            entriesJson: searchModel.footerHelp
                        }
                    }
                }
            }
        }
    }
}
