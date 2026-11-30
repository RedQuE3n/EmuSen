pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Eclipse 2.0 Collections Hub: tinted forest backdrop, subtabs, 2-col fanned cards, right inspector aside, and Edit Games picker.
Kit.NormalizedCanvas {
    id: canvas
    objectName: "collectionsCanvas"
    required property Screens screens
    required property LibraryModel library
    required property Clock clock
    required property int battery
    required property int padFamily
    required property bool splashShown
    property bool bigScreen: true

    readonly property real boardHeight: 1200
    readonly property real boardUnit: Kit.CanvasUnits.designHeight / canvas.boardHeight
    readonly property var view: collectionsModel.meta
    readonly property var selectedCol: canvas.view?.selected ?? null
    readonly property real stageWidth: canvas.width - 192 * canvas.boardUnit
    readonly property real asideWidth: Math.round(canvas.stageWidth * 0.305)
    readonly property real colGap: 24 * canvas.boardUnit
    readonly property real gridAreaWidth: canvas.stageWidth - canvas.asideWidth - canvas.colGap
    readonly property real cardGap: 22 * canvas.boardUnit
    readonly property real cardWidth: (canvas.gridAreaWidth - canvas.cardGap) / 2
    readonly property real cardHeight: 332 * canvas.boardUnit
    readonly property int focusedRow: Math.floor(collectionsModel.focused / 2)
    readonly property bool modalOpen: collectionsModel.dialogOpen || collectionsModel.typingOpen || collectionsModel.pickerOpen
    readonly property bool sheetOpen: frame.controller.sheetOpen
    onSheetOpenChanged: {
        if (!canvas.sheetOpen) collectionsModel.dialogSettled()
        if (!canvas.sheetOpen && canvas.visible && !canvas.splashShown) canvas.focusActive()
    }

    // Under the quick menu the hub stays drawn and takes no input.
    readonly property bool underHomeCard: canvas.screens.shown === Screens.HomeCard && canvas.screens.homeCardOrigin === Screens.Collections
    visible: canvas.bigScreen && (canvas.screens.shown === Screens.Collections || canvas.underHomeCard)
    onVisibleChanged: {
        if (canvas.visible && canvas.library) canvas.library.ensureMetadata()
        if (canvas.visible) collectionsModel.refresh()
        if (canvas.visible && !canvas.splashShown) canvas.focusActive()
    }
    signal focusActive()
    onFocusActive: {
        if (collectionsModel.typingOpen) collectionKeyboard.forceActiveFocus()
        else if (collectionsModel.pickerOpen) pickerOverlay.forceActiveFocus()
        else if (!collectionsModel.dialogOpen && !canvas.sheetOpen) mainFocus.forceActiveFocus()
    }

    CollectionsEclipseModel {
        id: collectionsModel
        objectName: "collectionsEclipseModel"
        library: canvas.library
        screens: canvas.screens
        onTypingOpenChanged: {
            if (collectionsModel.typingOpen) {
                nameTypist.setText(collectionsModel.typingInitial, collectionsModel.typingInitial.length)
                if (!canvas.splashShown) collectionKeyboard.forceActiveFocus()
            } else if (canvas.visible && !canvas.splashShown && !collectionsModel.dialogOpen && !collectionsModel.pickerOpen) {
                mainFocus.forceActiveFocus()
            }
        }
        onPickerOpenChanged: {
            if (collectionsModel.pickerOpen && !canvas.splashShown) pickerOverlay.forceActiveFocus()
            else if (canvas.visible && !canvas.splashShown && !collectionsModel.dialogOpen && !collectionsModel.typingOpen) mainFocus.forceActiveFocus()
        }
        onDialogOpenChanged: if (!canvas.modalOpen && !canvas.sheetOpen && canvas.visible && !canvas.splashShown) mainFocus.forceActiveFocus()
    }

    Connections {
        target: canvas.library
        enabled: canvas.visible
        function onLoadingChanged() { collectionsModel.refresh() }
        function onCollectionsChanged() { collectionsModel.refresh() }
        function onMetadataChanged() { collectionsModel.refresh() }
    }
    Connections {
        target: canvas.library
        function onCollectionProblem(message) { collectionsModel.showProblem(message) }
    }

    Kit.KeyboardModel {
        id: nameTypist
        objectName: "collectionTypist"
        layouts: collectionsModel.layouts
        onClosed: (kept) => collectionsModel.finishTyping(kept, nameTypist.text)
    }

    EclipseListModel {
        id: cardsModel
        rows: collectionsModel.cardsJson
    }

    EclipseListModel {
        id: pickerModel
        rows: collectionsModel.pickerGamesJson
    }

    Kit.Frame {
        id: frame
        objectName: "collectionsFrame"
        anchors.fill: parent
        focus: !canvas.splashShown && canvas.visible && !canvas.underHomeCard
        form: Kit.Forms.BigScreen
        surfaceDrawn: false
        helpShown: false
        padFamily: canvas.padFamily
        controller.navigationShown: false
        controller.actionLines: collectionsModel.dialogOpen || collectionsModel.pickerOpen ? "" : collectionsModel.typingOpen ? (canvas.view.typingActionLines ?? "") : (canvas.view.actionLines ?? "")

        Connections {
            target: frame.controller
            enabled: !canvas.modalOpen
            function onBackDeclined() { canvas.screens.back() }
            function onActionInvoked(key) { collectionsModel.handleAction(key) }
        }
        Connections {
            target: frame.controller
            enabled: collectionsModel.typingOpen
            function onActionInvoked(key) { nameTypist.act(key) }
        }

        Item {
            x: -frame.safeX
            y: -frame.safeY
            width: canvas.width
            height: canvas.height

            Rectangle {
                anchors.fill: parent
                color: Kit.Tokens.surface
            }

            Kit.Backdrop {
                objectName: "collectionsBackdrop"
                anchors.fill: parent
                pixelScale: canvas.unit
            }

            EclipseLimbBackdrop {
                objectName: "collectionsLimbBackdrop"
                anchors.fill: parent
                unit: canvas.boardUnit
                pixelScale: canvas.unit
                accentOverride: canvas.view.accentTint ?? ThemeInk.corona
            }

            EclipseSectionHeader {
                unit: canvas.boardUnit
                navSections: canvas.view.navSections ?? []
                battery: canvas.battery
                clockText: canvas.clock.shortTime
                padFamily: canvas.padFamily
                onSectionSelected: (key) => canvas.screens.openSection(key)
                onSearchRequested: canvas.screens.act(canvas.view.searchAction ?? "")
                onQuickMenuRequested: canvas.screens.home()
            }

            FocusScope {
                id: mainFocus
                anchors.fill: parent
                enabled: !canvas.modalOpen && !canvas.underHomeCard
                focus: !canvas.modalOpen
                Keys.onPressed: (event) => event.accepted = collectionsModel.handleKey(event.key)

                // Subtab filter pills and Smart Rule / New Custom List controls.
                Item {
                    id: subtabBar
                    objectName: "collectionsSubtabs"
                    x: 96 * canvas.boardUnit
                    y: 128 * canvas.boardUnit
                    width: canvas.stageWidth
                    height: 48 * canvas.boardUnit

                    Row {
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 10 * canvas.boardUnit

                        Repeater {
                            model: canvas.view.subtabs ?? []
                            Rectangle {
                                id: subPill
                                required property var modelData
                                readonly property bool active: subPill.modelData.active === true
                                objectName: "collectionsSubtab." + (subPill.modelData.key ?? "")
                                width: subText.width + 32 * canvas.boardUnit
                                height: 42 * canvas.boardUnit
                                radius: 21 * canvas.boardUnit
                                color: subPill.active ? Kit.Tokens.accent : ThemeInk.glassPill
                                border.width: 1 * canvas.boardUnit
                                border.color: subPill.active ? Kit.Tokens.accent : ThemeInk.hairline

                                CardLine {
                                    id: subText
                                    anchors.centerIn: parent
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: subPill.modelData.label ?? ""
                                    size: 16
                                    weight: subPill.active ? Font.Bold : Font.Normal
                                    color: subPill.active ? Kit.Tokens.overAccent : Kit.Tokens.text
                                }

                                TapHandler {
                                    onTapped: collectionsModel.setFilter(subPill.modelData.key ?? (canvas.view.allFilterKey ?? ""))
                                }
                            }
                        }

                        Rectangle {
                            id: autoTogglePill
                            objectName: "collectionsAutoToggle"
                            width: autoToggleText.width + 32 * canvas.boardUnit
                            height: 42 * canvas.boardUnit
                            radius: 21 * canvas.boardUnit
                            color: collectionsModel.autoVisible ? ThemeInk.successFill : ThemeInk.glassPill
                            border.width: 1 * canvas.boardUnit
                            border.color: collectionsModel.autoVisible ? ThemeInk.success : ThemeInk.hairline

                            CardLine {
                                id: autoToggleText
                                anchors.centerIn: parent
                                unit: canvas.boardUnit
                                boardLine: true
                                text: canvas.view.autoLabel ?? ""
                                size: 15
                                weight: Font.DemiBold
                                color: collectionsModel.autoVisible ? Kit.Tokens.text : Kit.Tokens.muted
                            }

                            TapHandler {
                                onTapped: collectionsModel.toggleAutoVisible()
                            }
                        }
                    }

                    Row {
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 12 * canvas.boardUnit

                        Rectangle {
                            id: smartRuleBtn
                            objectName: "collectionsSmartRuleBtn"
                            width: smartRuleRow.implicitWidth + 32 * canvas.boardUnit
                            height: 42 * canvas.boardUnit
                            radius: 21 * canvas.boardUnit
                            color: ThemeInk.glassStrong
                            border.width: 1 * canvas.boardUnit
                            border.color: ThemeInk.hairline

                            Row {
                                id: smartRuleRow
                                anchors.centerIn: parent
                                spacing: 8 * canvas.boardUnit
                                CardLine {
                                    anchors.verticalCenter: parent.verticalCenter
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.view.smartRuleLabel ?? ""
                                    size: 15
                                    weight: Font.DemiBold
                                    color: Kit.Tokens.text
                                }
                                Rectangle {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: plannedTxt.width + 14 * canvas.boardUnit
                                    height: 22 * canvas.boardUnit
                                    radius: 11 * canvas.boardUnit
                                    color: ThemeInk.attentionFill
                                    border.width: 1 * canvas.boardUnit
                                    border.color: ThemeInk.attention
                                    CardLine {
                                        id: plannedTxt
                                        anchors.centerIn: parent
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.view.plannedBadge ?? ""
                                        size: 11
                                        weight: Font.Bold
                                        color: ThemeInk.attention
                                    }
                                }
                            }

                            TapHandler {
                                onTapped: collectionsModel.startSmartRule()
                            }
                        }

                        Rectangle {
                            id: newListBtn
                            objectName: "newCollectionCard"
                            width: newListRow.implicitWidth + 34 * canvas.boardUnit
                            height: 42 * canvas.boardUnit
                            radius: 21 * canvas.boardUnit
                            color: Kit.Tokens.accent

                            Row {
                                id: newListRow
                                anchors.centerIn: parent
                                spacing: 8 * canvas.boardUnit
                                CardGlyph {
                                    anchors.verticalCenter: parent.verticalCenter
                                    unit: canvas.boardUnit
                                    button: Kit.Pad.Search
                                    family: canvas.padFamily
                                    lead: false
                                    side: 22
                                    letterSize: 12
                                    ink: Kit.Tokens.overAccent
                                    ring: Kit.Tokens.overAccent
                                }
                                CardLine {
                                    objectName: "newCollectionLabel"
                                    anchors.verticalCenter: parent.verticalCenter
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.view.newCardLabel ?? ""
                                    size: 15
                                    weight: Font.Bold
                                    color: Kit.Tokens.overAccent
                                }
                            }

                            TapHandler {
                                onTapped: collectionsModel.startCreate()
                            }
                        }
                    }
                }

                // Left 2-column collection card grid.
                GridView {
                    id: scroller
                    objectName: "collectionsGrid"
                    x: 76 * canvas.boardUnit
                    y: 186 * canvas.boardUnit
                    width: canvas.gridAreaWidth + 40 * canvas.boardUnit
                    height: canvas.height - 280 * canvas.boardUnit
                    leftMargin: 20 * canvas.boardUnit
                    rightMargin: 0
                    topMargin: 16 * canvas.boardUnit
                    bottomMargin: 24 * canvas.boardUnit
                    cellWidth: canvas.cardWidth + canvas.cardGap
                    cellHeight: canvas.cardHeight + canvas.cardGap
                    reuseItems: true
                    interactive: true
                    boundsBehavior: Flickable.StopAtBounds
                    clip: true
                    model: cardsModel
                    contentY: (canvas.focusedRow >= 2 ? (canvas.focusedRow - 1) * (canvas.cardHeight + canvas.cardGap) : 0) - 16 * canvas.boardUnit

                    delegate: Item {
                        id: card
                        required property int index
                        required property var model
                        readonly property var itemData: card.model.item
                        readonly property bool focusedCard: !canvas.modalOpen && collectionsModel.focused === card.index
                        readonly property var covers: card.itemData.covers
                        readonly property bool isCustom: card.itemData.mutable === true

                        objectName: card.itemData.objectName ?? ""
                        width: canvas.cardWidth
                        height: canvas.cardHeight

                        Kit.FocusRing {
                            objectName: "collectionCardRing." + card.index
                            anchors.fill: parent
                            visible: card.focusedCard
                            radius: 22 * canvas.boardUnit
                            gap: 4 * canvas.boardUnit
                            thickness: 3 * canvas.boardUnit
                            glowColor: ThemeInk.glowMid
                            glowBlur: 40 * canvas.boardUnit
                            glowSpread: 8 * canvas.boardUnit
                            pixelScale: canvas.unit
                        }

                        Rectangle {
                            objectName: "collectionCardBg." + card.index
                            anchors.fill: parent
                            radius: 22 * canvas.boardUnit
                            color: card.focusedCard ? Kit.Tokens.surfaceRaised : ThemeInk.glassStrong
                            border.width: (card.focusedCard ? 2 : 1) * canvas.boardUnit
                            border.color: card.focusedCard ? Kit.Tokens.coronaColor : ThemeInk.hairline
                            clip: true

                            Rectangle {
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.top: parent.top
                                height: parent.height * 0.65
                                gradient: Gradient {
                                    GradientStop { position: 0.0; color: Qt.alpha(card.itemData.glow ?? ThemeInk.corona, 0.16) }
                                    GradientStop { position: 1.0; color: "transparent" }
                                }
                            }
                        }

                        // Centered 3-cover vertical fan stage.
                        Item {
                            id: fanStage
                            x: 24 * canvas.boardUnit
                            y: 20 * canvas.boardUnit
                            width: parent.width - 48 * canvas.boardUnit
                            height: 208 * canvas.boardUnit

                            EclipseArtPlate {
                                x: (fanStage.width - width) / 2 - 64 * canvas.boardUnit
                                y: 24 * canvas.boardUnit
                                width: 122 * canvas.boardUnit
                                height: 164 * canvas.boardUnit
                                rotation: -9
                                radius: 11
                                unit: canvas.boardUnit
                                pixelScale: canvas.unit
                                cover: card.covers && card.covers.length > 1 ? (card.covers[1].cover ?? "") : ""
                                slot: 1
                                swatch: card.covers && card.covers.length > 1 ? card.covers[1] : null
                            }

                            EclipseArtPlate {
                                x: (fanStage.width - width) / 2 + 64 * canvas.boardUnit
                                y: 24 * canvas.boardUnit
                                width: 122 * canvas.boardUnit
                                height: 164 * canvas.boardUnit
                                rotation: 9
                                radius: 11
                                unit: canvas.boardUnit
                                pixelScale: canvas.unit
                                cover: card.covers && card.covers.length > 2 ? (card.covers[2].cover ?? "") : ""
                                slot: 2
                                swatch: card.covers && card.covers.length > 2 ? card.covers[2] : null
                            }

                            EclipseArtPlate {
                                x: (fanStage.width - width) / 2
                                y: 10 * canvas.boardUnit
                                width: 138 * canvas.boardUnit
                                height: 186 * canvas.boardUnit
                                radius: 12
                                unit: canvas.boardUnit
                                pixelScale: canvas.unit
                                shadowBlur: 24
                                shadowOffsetY: 10
                                shadowColor: ThemeInk.shadowStrong
                                cover: card.covers && card.covers.length > 0 ? (card.covers[0].cover ?? "") : ""
                                slot: 0
                                swatch: card.covers && card.covers.length > 0 ? card.covers[0] : null
                            }
                        }

                        Column {
                            x: 24 * canvas.boardUnit
                            anchors.bottom: parent.bottom
                            anchors.bottomMargin: 20 * canvas.boardUnit
                            width: parent.width - 48 * canvas.boardUnit
                            spacing: 6 * canvas.boardUnit

                            RowLayout {
                                width: parent.width
                                spacing: 8 * canvas.boardUnit

                                CardLine {
                                    objectName: "collectionCardTitle." + card.index
                                    Layout.fillWidth: true
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: card.itemData.name ?? ""
                                    size: 24
                                    weight: Font.Bold
                                    color: Kit.Tokens.text
                                    elide: Text.ElideRight
                                }

                                Rectangle {
                                    Layout.preferredWidth: badgeLbl.width + 20 * canvas.boardUnit
                                    Layout.preferredHeight: 26 * canvas.boardUnit
                                    radius: 13 * canvas.boardUnit
                                    color: card.isCustom ? ThemeInk.attentionFill : ThemeInk.successFill
                                    border.width: 1 * canvas.boardUnit
                                    border.color: card.isCustom ? ThemeInk.coronaSoft : ThemeInk.success

                                    CardLine {
                                        id: badgeLbl
                                        anchors.centerIn: parent
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: card.itemData.kindLabel ?? ""
                                        size: 13
                                        weight: Font.Bold
                                        color: card.isCustom ? Kit.Tokens.coronaColor : ThemeInk.success
                                    }
                                }
                            }

                            CardLine {
                                objectName: "collectionCardMeta." + card.index
                                width: parent.width
                                unit: canvas.boardUnit
                                boardLine: true
                                text: card.itemData.meta ?? ""
                                size: 16
                                weight: Font.Normal
                                color: Kit.Tokens.muted
                                elide: Text.ElideRight
                            }
                        }

                        TapHandler {
                            onTapped: {
                                if (collectionsModel.focused === card.index) collectionsModel.openSlot(card.index)
                                else collectionsModel.focusSlot(card.index)
                            }
                            onDoubleTapped: collectionsModel.openSlot(card.index)
                        }
                    }
                }

                // Right set2-aside inspector for the focused collection.
                Rectangle {
                    id: asidePanel
                    objectName: "collectionsAside"
                    visible: Boolean(canvas.selectedCol)
                    x: 96 * canvas.boardUnit + canvas.gridAreaWidth + canvas.colGap
                    y: 202 * canvas.boardUnit
                    width: canvas.asideWidth
                    height: canvas.height - 304 * canvas.boardUnit
                    radius: 24 * canvas.boardUnit
                    color: ThemeInk.glassStrong
                    border.width: 1 * canvas.boardUnit
                    border.color: ThemeInk.hairline

                    ColumnLayout {
                        anchors.fill: parent
                        anchors.margins: 26 * canvas.boardUnit
                        spacing: 14 * canvas.boardUnit

                        RowLayout {
                            Layout.fillWidth: true
                            Rectangle {
                                Layout.preferredWidth: asideKindTxt.width + 22 * canvas.boardUnit
                                Layout.preferredHeight: 28 * canvas.boardUnit
                                radius: 14 * canvas.boardUnit
                                color: (canvas.selectedCol?.mutable === true) ? ThemeInk.attentionFill : ThemeInk.glassPill
                                border.width: 1 * canvas.boardUnit
                                border.color: (canvas.selectedCol?.mutable === true) ? ThemeInk.coronaSoft : ThemeInk.hairline
                                CardLine {
                                    id: asideKindTxt
                                    anchors.centerIn: parent
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.selectedCol?.kindBadge ?? ""
                                    size: 12
                                    weight: Font.Bold
                                    color: (canvas.selectedCol?.mutable === true) ? Kit.Tokens.coronaColor : Kit.Tokens.muted
                                }
                            }
                            Item { Layout.fillWidth: true }
                            CardLine {
                                objectName: "collectionsAsideCount"
                                unit: canvas.boardUnit
                                boardLine: true
                                text: canvas.selectedCol?.countUpper ?? ""
                                size: 14
                                family: Kit.Tokens.faceCode
                                color: ThemeInk.dim
                            }
                        }

                        CardLine {
                            objectName: "collectionsAsideTitle"
                            Layout.fillWidth: true
                            unit: canvas.boardUnit
                            boardLine: true
                            text: canvas.selectedCol?.name ?? ""
                            size: 32
                            weight: Font.Bold
                            color: Kit.Tokens.text
                            elide: Text.ElideRight
                        }

                        CardLine {
                            objectName: "collectionsAsideDesc"
                            Layout.fillWidth: true
                            unit: canvas.boardUnit
                            boardLine: true
                            text: canvas.selectedCol?.desc ?? ""
                            size: 16
                            color: Kit.Tokens.muted
                            wrapMode: Text.WordWrap
                        }

                        // Up to 4 sample game mini-cards from the focused collection.
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 10 * canvas.boardUnit

                            Repeater {
                                model: canvas.selectedCol?.sampleGames ?? []
                                Rectangle {
                                    id: sampleCard
                                    required property int index
                                    required property var modelData
                                    objectName: "collectionsSampleGame." + sampleCard.index
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 68 * canvas.boardUnit
                                    radius: 14 * canvas.boardUnit
                                    color: ThemeInk.surfaceRaised
                                    border.width: 1 * canvas.boardUnit
                                    border.color: ThemeInk.hairline

                                    RowLayout {
                                        anchors.fill: parent
                                        anchors.margins: 10 * canvas.boardUnit
                                        spacing: 12 * canvas.boardUnit

                                        EclipseArtPlate {
                                            Layout.preferredWidth: 40 * canvas.boardUnit
                                            Layout.preferredHeight: 50 * canvas.boardUnit
                                            radius: 6
                                            unit: canvas.boardUnit
                                            pixelScale: canvas.unit
                                            cover: sampleCard.modelData.cover ?? ""
                                            slot: sampleCard.index
                                            swatch: sampleCard.modelData.swatch ?? null
                                        }

                                        ColumnLayout {
                                            Layout.fillWidth: true
                                            spacing: 3 * canvas.boardUnit
                                            CardLine {
                                                Layout.fillWidth: true
                                                unit: canvas.boardUnit
                                                boardLine: true
                                                text: sampleCard.modelData.title ?? ""
                                                size: 16
                                                weight: Font.DemiBold
                                                color: Kit.Tokens.text
                                                elide: Text.ElideRight
                                            }
                                            CardLine {
                                                Layout.fillWidth: true
                                                unit: canvas.boardUnit
                                                boardLine: true
                                                text: sampleCard.modelData.meta ?? ""
                                                size: 13
                                                color: ThemeInk.dim
                                                elide: Text.ElideRight
                                            }
                                        }
                                    }

                                    TapHandler {
                                        onTapped: collectionsModel.openSampleGame(sampleCard.modelData.path ?? "")
                                    }
                                }
                            }
                        }

                        Item { Layout.fillHeight: true }

                        // Primary Open CTA + Pin / Edit Games / Rename / Delete action buttons.
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 10 * canvas.boardUnit

                            Rectangle {
                                objectName: "collectionsOpenBtn"
                                Layout.fillWidth: true
                                Layout.preferredHeight: 50 * canvas.boardUnit
                                radius: 25 * canvas.boardUnit
                                color: Kit.Tokens.accent

                                Row {
                                    anchors.centerIn: parent
                                    spacing: 10 * canvas.boardUnit
                                    CardGlyph {
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: canvas.boardUnit
                                        button: Kit.Pad.Accept
                                        family: canvas.padFamily
                                        lead: false
                                        side: 24
                                        letterSize: 13
                                        ink: Kit.Tokens.overAccent
                                        ring: Kit.Tokens.overAccent
                                    }
                                    CardLine {
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.selectedCol?.openLabel ?? ""
                                        size: 17
                                        weight: Font.Bold
                                        color: Kit.Tokens.overAccent
                                    }
                                }

                                TapHandler {
                                    onTapped: collectionsModel.openSlot(collectionsModel.focused)
                                }
                            }

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 8 * canvas.boardUnit

                                Rectangle {
                                    objectName: "collectionsPinBtn"
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 42 * canvas.boardUnit
                                    radius: 21 * canvas.boardUnit
                                    color: ThemeInk.glassPill
                                    border.width: 1 * canvas.boardUnit
                                    border.color: ThemeInk.hairline
                                    CardLine {
                                        anchors.centerIn: parent
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.selectedCol?.pinLabel ?? ""
                                        size: 14
                                        weight: Font.DemiBold
                                        color: Kit.Tokens.text
                                    }
                                    TapHandler {
                                        onTapped: collectionsModel.togglePin()
                                    }
                                }

                                Rectangle {
                                    objectName: "collectionsEditGamesBtn"
                                    visible: canvas.selectedCol?.mutable === true
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 42 * canvas.boardUnit
                                    radius: 21 * canvas.boardUnit
                                    color: ThemeInk.glassPill
                                    border.width: 1 * canvas.boardUnit
                                    border.color: ThemeInk.hairline
                                    CardLine {
                                        anchors.centerIn: parent
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.view.editGamesLabel ?? ""
                                        size: 14
                                        weight: Font.DemiBold
                                        color: Kit.Tokens.text
                                    }
                                    TapHandler {
                                        onTapped: collectionsModel.openEditGames()
                                    }
                                }
                            }

                            RowLayout {
                                visible: canvas.selectedCol?.mutable === true
                                Layout.fillWidth: true
                                spacing: 8 * canvas.boardUnit

                                Rectangle {
                                    objectName: "collectionsRenameBtn"
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 40 * canvas.boardUnit
                                    radius: 20 * canvas.boardUnit
                                    color: ThemeInk.glassPill
                                    border.width: 1 * canvas.boardUnit
                                    border.color: ThemeInk.hairline
                                    CardLine {
                                        anchors.centerIn: parent
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.view.renameLabel ?? ""
                                        size: 14
                                        weight: Font.DemiBold
                                        color: Kit.Tokens.text
                                    }
                                    TapHandler {
                                        onTapped: collectionsModel.startRename()
                                    }
                                }

                                Rectangle {
                                    objectName: "collectionsDeleteBtn"
                                    Layout.preferredWidth: 116 * canvas.boardUnit
                                    Layout.preferredHeight: 40 * canvas.boardUnit
                                    radius: 20 * canvas.boardUnit
                                    color: ThemeInk.errorFill
                                    border.width: 1 * canvas.boardUnit
                                    border.color: ThemeInk.error
                                    CardLine {
                                        anchors.centerIn: parent
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.view.deleteLabel ?? ""
                                        size: 14
                                        weight: Font.Bold
                                        color: ThemeInk.error
                                    }
                                    TapHandler {
                                        onTapped: collectionsModel.startDelete()
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Bottom help bar and collection summary.
            Item {
                objectName: "collectionsFooter"
                x: 96 * canvas.boardUnit
                y: canvas.height - 78 * canvas.boardUnit
                width: canvas.stageWidth
                height: 38 * canvas.boardUnit
                enabled: !canvas.modalOpen

                EclipseBoardHelpBar {
                    objectName: "collectionsHelp"
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    controller: frame.controller
                    padFamily: canvas.padFamily
                    unit: canvas.boardUnit
                    entriesJson: collectionsModel.footerHelp
                }

                CardLine {
                    objectName: "collectionsFooterSummary"
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    unit: canvas.boardUnit
                    boardLine: true
                    text: collectionsModel.footerRight
                    size: 18
                    weight: Font.Normal
                    color: ThemeInk.body
                }
            }

            // Multi-game Edit Games picker modal overlay.
            FocusScope {
                id: pickerOverlay
                objectName: "collectionEditGamesOverlay"
                anchors.fill: parent
                visible: collectionsModel.pickerOpen
                focus: collectionsModel.pickerOpen
                z: 18
                Keys.onEscapePressed: collectionsModel.finishPicker(false)

                Rectangle {
                    anchors.fill: parent
                    color: ThemeInk.glassStrong
                    MouseArea {
                        anchors.fill: parent
                        onClicked: collectionsModel.finishPicker(false)
                    }
                }

                Rectangle {
                    anchors.centerIn: parent
                    width: Math.min(canvas.stageWidth - 80 * canvas.boardUnit, 960 * canvas.boardUnit)
                    height: canvas.height - 220 * canvas.boardUnit
                    radius: 26 * canvas.boardUnit
                    color: Kit.Tokens.surface
                    border.width: 1.5 * canvas.boardUnit
                    border.color: ThemeInk.coronaSoft

                    MouseArea { anchors.fill: parent }

                    ColumnLayout {
                        anchors.fill: parent
                        anchors.margins: 28 * canvas.boardUnit
                        spacing: 16 * canvas.boardUnit

                        RowLayout {
                            Layout.fillWidth: true
                            CardLine {
                                objectName: "pickerModalTitle"
                                Layout.fillWidth: true
                                unit: canvas.boardUnit
                                boardLine: true
                                text: collectionsModel.pickerTitle
                                size: 28
                                weight: Font.Bold
                                color: Kit.Tokens.text
                            }
                            CardLine {
                                objectName: "pickerSelectedBadge"
                                unit: canvas.boardUnit
                                boardLine: true
                                text: collectionsModel.pickerSelectedCount + (canvas.view.selectedSuffix ?? "")
                                size: 16
                                family: Kit.Tokens.faceCode
                                color: Kit.Tokens.coronaColor
                            }
                        }

                        ListView {
                            objectName: "pickerGamesList"
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            clip: true
                            spacing: 8 * canvas.boardUnit
                            model: pickerModel
                            delegate: Rectangle {
                                id: pickRow
                                required property int index
                                required property var model
                                readonly property var itemData: pickRow.model.item
                                readonly property bool checked: pickRow.itemData.selected === true
                                objectName: pickRow.itemData.objectName ?? ""
                                width: ListView.view.width
                                height: 62 * canvas.boardUnit
                                radius: 14 * canvas.boardUnit
                                color: pickRow.checked ? ThemeInk.attentionFill : ThemeInk.surfaceRaised
                                border.width: 1 * canvas.boardUnit
                                border.color: pickRow.checked ? Kit.Tokens.coronaColor : ThemeInk.hairline

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.margins: 12 * canvas.boardUnit
                                    spacing: 14 * canvas.boardUnit

                                    Rectangle {
                                        Layout.preferredWidth: 26 * canvas.boardUnit
                                        Layout.preferredHeight: 26 * canvas.boardUnit
                                        radius: 7 * canvas.boardUnit
                                        color: pickRow.checked ? Kit.Tokens.accent : "transparent"
                                        border.width: 2 * canvas.boardUnit
                                        border.color: pickRow.checked ? Kit.Tokens.accent : ThemeInk.pillBorder
                                        CardLine {
                                            visible: pickRow.checked
                                            anchors.centerIn: parent
                                            unit: canvas.boardUnit
                                            boardLine: true
                                            text: canvas.view.checkMark ?? ""
                                            size: 16
                                            weight: Font.Bold
                                            color: Kit.Tokens.overAccent
                                        }
                                    }

                                    CardLine {
                                        Layout.fillWidth: true
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: pickRow.itemData.title ?? ""
                                        size: 18
                                        weight: Font.DemiBold
                                        color: Kit.Tokens.text
                                        elide: Text.ElideRight
                                    }

                                    CardLine {
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: pickRow.itemData.console ?? ""
                                        size: 14
                                        family: Kit.Tokens.faceCode
                                        color: Kit.Tokens.muted
                                    }
                                }

                                TapHandler {
                                    onTapped: collectionsModel.togglePickerGame(pickRow.itemData.index ?? pickRow.index)
                                }
                            }
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 12 * canvas.boardUnit
                            Item { Layout.fillWidth: true }
                            Rectangle {
                                objectName: "pickerCancelBtn"
                                Layout.preferredWidth: 140 * canvas.boardUnit
                                Layout.preferredHeight: 46 * canvas.boardUnit
                                radius: 23 * canvas.boardUnit
                                color: ThemeInk.glassPill
                                border.width: 1 * canvas.boardUnit
                                border.color: ThemeInk.hairline
                                CardLine {
                                    anchors.centerIn: parent
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.view.cancelLabel ?? ""
                                    size: 16
                                    color: Kit.Tokens.text
                                }
                                TapHandler {
                                    onTapped: collectionsModel.finishPicker(false)
                                }
                            }
                            Rectangle {
                                objectName: "pickerSaveBtn"
                                Layout.preferredWidth: 180 * canvas.boardUnit
                                Layout.preferredHeight: 46 * canvas.boardUnit
                                radius: 23 * canvas.boardUnit
                                color: Kit.Tokens.accent
                                CardLine {
                                    anchors.centerIn: parent
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.view.saveChangesLabel ?? ""
                                    size: 16
                                    weight: Font.Bold
                                    color: Kit.Tokens.overAccent
                                }
                                TapHandler {
                                    onTapped: collectionsModel.finishPicker(true)
                                }
                            }
                        }
                    }
                }
            }

            // Create / Rename collection keyboard overlay.
            FocusScope {
                id: typingOverlay
                anchors.fill: parent
                visible: collectionsModel.typingOpen
                focus: collectionsModel.typingOpen
                z: 20

                Rectangle {
                    anchors.fill: parent
                    color: ThemeInk.glassStrong
                    MouseArea { anchors.fill: parent }
                }

                Column {
                    anchors.horizontalCenter: parent.horizontalCenter
                    y: 120 * canvas.boardUnit
                    width: 1446 * canvas.boardUnit
                    spacing: 24 * canvas.boardUnit

                    CardLine {
                        objectName: "collectionTypingTitle"
                        unit: canvas.boardUnit
                        boardLine: true
                        text: collectionsModel.typingTitle
                        size: 40
                        weight: Font.DemiBold
                        color: Kit.Tokens.text
                    }

                    CardLine {
                        unit: canvas.boardUnit
                        boardLine: true
                        text: collectionsModel.typingPrompt
                        size: 22
                        weight: Font.Normal
                        color: Kit.Tokens.muted
                    }

                    Item {
                        width: parent.width
                        height: 104 * canvas.boardUnit

                        Kit.FocusRing {
                            anchors.fill: parent
                            radius: 52 * canvas.boardUnit
                            gap: 3 * canvas.boardUnit
                            thickness: 3 * canvas.boardUnit
                            glowColor: ThemeInk.glowRing
                            glowBlur: 46 * canvas.boardUnit
                            glowSpread: 8 * canvas.boardUnit
                            pixelScale: canvas.unit
                        }

                        Rectangle {
                            anchors.fill: parent
                            radius: 52 * canvas.boardUnit
                            color: Kit.Tokens.inputSurface
                        }

                        CardLine {
                            objectName: "collectionTyped"
                            x: 36 * canvas.boardUnit
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - 72 * canvas.boardUnit
                            unit: canvas.boardUnit
                            boardLine: true
                            text: nameTypist.text
                            size: 40
                            weight: Font.DemiBold
                            color: Kit.Tokens.text
                            elide: Text.ElideRight
                        }
                    }

                    EclipseKeyboard {
                        id: collectionKeyboard
                        unit: canvas.boardUnit
                        pixelScale: canvas.unit
                        typist: nameTypist
                        focus: collectionsModel.typingOpen
                        activeFocusOnKeys: collectionsModel.typingOpen && !canvas.splashShown
                        eraseIcon: canvas.view.eraseIcon ?? ""
                        keyPrefix: canvas.view.keyPrefix ?? ""
                        keyRingPrefix: canvas.view.keyRingPrefix ?? ""
                        keyBgPrefix: canvas.view.keyBgPrefix ?? ""
                        keyTextPrefix: canvas.view.keyTextPrefix ?? ""
                    }
                }
            }
        }
    }

    QuestionHost {
        id: dialogHost
        objectName: "collectionsDialog"
        controller: frame.controller
        showing: collectionsModel.dialogOpen
        title: collectionsModel.dialogTitle
        message: collectionsModel.dialogMessage
        choices: collectionsModel.dialogChoices
        backIndex: collectionsModel.dialogBackIndex
        padFamily: canvas.padFamily
        onChosen: (idx) => collectionsModel.dialogChoose(idx)
    }
}
