pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Theme

// Main tab bodies (Overview, States, Media, Details/Options/Cheats/Package rows and aside) for Eclipse 2.0 Game screen.
Item {
    id: body
    required property real unit
    required property real pixelScale
    required property real margin
    required property var controller
    required property bool inSubpage
    required property bool inPackage
    required property Item firstPillItem
    readonly property bool rowsVisible: rowsBox.visible
    readonly property bool rowsActiveFocus: rowsBox.activeFocus
    readonly property bool cardsActiveFocus: cards.activeFocus
    readonly property int cardsCount: cards.count
    readonly property int cardsCurrentIndex: cards.currentIndex
    readonly property Item focusedRowItem: (boardRows.currentItem as PageRowSlot)?.rowItem ?? (boardRows.itemAtIndex(Page.focusedContent) as PageRowSlot)?.rowItem ?? (boardRows.itemAtIndex(0) as PageRowSlot)?.rowItem ?? null
    readonly property Item firstRowItem: (boardRows.currentItem as PageRowSlot)?.rowItem ?? (boardRows.itemAtIndex(0) as PageRowSlot)?.rowItem ?? null
    readonly property Item focusedCardItem: (cards.currentItem as CardSlot)?.walk ?? (cards.itemAtIndex(0) as CardSlot)?.walk ?? null
    readonly property Item focusedMediaItem: (mediaList.currentItem as MediaSlot)?.walk ?? (mediaList.itemAtIndex(0) as MediaSlot)?.walk ?? null
    signal focusFirstPill(int reason)
    signal focusTrail()
    signal focusPackageRow(int at)
    signal focusFirstRow(int reason)
    signal focusCurrentMedia()
    signal focusFirstMedia()
    signal focusDownFromPill()

    anchors.fill: parent

    Ink {
        id: ink
    }
    GameInk {
        id: own
    }

    onFocusPackageRow: (at) => {
        const idx = Math.min(Math.max(at, 0), Math.max(boardRows.count - 1, 0))
        boardRows.positionViewAtIndex(idx, ListView.Contain)
        boardRows.currentIndex = idx
        const item = (boardRows.currentItem as PageRowSlot)?.rowItem ?? (boardRows.itemAtIndex(idx) as PageRowSlot)?.rowItem
        item?.forceActiveFocus()
    }

    onFocusFirstRow: (reason) => {
        if (!rowsBox.visible || boardRows.count <= 0)
            return
        boardRows.positionViewAtIndex(0, ListView.Contain)
        boardRows.currentIndex = 0
        const item = (boardRows.currentItem as PageRowSlot)?.rowItem ?? (boardRows.itemAtIndex(0) as PageRowSlot)?.rowItem
        item?.forceActiveFocus(reason)
    }

    onFocusCurrentMedia: {
        if (mediaList.count > 0) {
            const at = Math.min(Math.max(mediaList.currentIndex, 0), mediaList.count - 1)
            mediaList.positionViewAtIndex(at, ListView.Contain)
            mediaList.currentIndex = at
            const item = (mediaList.currentItem as MediaSlot)?.walk ?? (mediaList.itemAtIndex(at) as MediaSlot)?.walk
            item?.forceActiveFocus()
        } else {
            body.focusFirstPill(Qt.OtherFocusReason)
        }
    }

    onFocusFirstMedia: {
        if (mediaList.count > 0) {
            mediaList.positionViewAtIndex(0, ListView.Contain)
            mediaList.currentIndex = 0
            const item = (mediaList.currentItem as MediaSlot)?.walk ?? (mediaList.itemAtIndex(0) as MediaSlot)?.walk
            item?.forceActiveFocus()
        } else {
            body.focusFirstPill(Qt.OtherFocusReason)
        }
    }

    onFocusDownFromPill: {
        if (Page.tab === Page.States && cards.count > 0) {
            cards.positionViewAtIndex(0, ListView.Contain)
            cards.currentIndex = 0
            const first = (cards.currentItem as CardSlot)?.walk
            first?.forceActiveFocus(Qt.TabFocusReason)
        } else if (Page.tab === Page.Media && mediaList.count > 0) {
            mediaList.positionViewAtIndex(0, ListView.Contain)
            mediaList.currentIndex = 0
            const first = (mediaList.currentItem as MediaSlot)?.walk
            first?.forceActiveFocus(Qt.TabFocusReason)
        } else if (rowsBox.visible && boardRows.count > 0) {
            boardRows.positionViewAtIndex(0, ListView.Contain)
            boardRows.currentIndex = 0
            const first = (boardRows.currentItem as PageRowSlot)?.rowItem
            first?.forceActiveFocus(Qt.TabFocusReason)
        }
    }

    component OverviewSpec: Rectangle {
        id: spec
        required property string heading
        required property string valueText
        property bool accentBorder: false
        property bool accentValue: false
        width: 213 * body.unit
        height: 92 * body.unit
        radius: 16 * body.unit
        color: Tokens.inputSurface
        border.width: body.unit
        border.color: spec.accentBorder ? Tokens.accent : ink.plateEdge
        Column {
            x: 16 * body.unit
            y: 14 * body.unit
            width: parent.width - 32 * body.unit
            spacing: 6 * body.unit
            Line {
                unit: body.unit
                width: parent.width
                text: spec.heading
                color: Tokens.muted
                size: 13
                weight: Font.DemiBold
                elide: Text.ElideRight
            }
            Line {
                unit: body.unit
                width: parent.width
                text: spec.valueText
                color: spec.accentValue ? Tokens.accent : Tokens.textStrong
                size: 22
                weight: Tokens.weightTitle
                elide: Text.ElideRight
            }
        }
    }

    // Overview: description + 4 spec cards on left, gameplay preview card on right (Eclipse 2.0).
    Item {
        id: overviewBox
        objectName: "gameOverview"
        visible: !body.inSubpage && Page.tab === Page.Overview
        x: body.margin
        y: 748 * body.unit
        width: (900 + 64 + 560) * body.unit
        height: 340 * body.unit
        onVisibleChanged: if (overviewBox.visible) body.focusFirstPill(Qt.OtherFocusReason)
        Line {
            id: overviewWords
            objectName: "gameOverviewWords"
            unit: body.unit
            width: 900 * body.unit
            text: Page.words
            color: Page.hasDescription ? ink.help : Tokens.muted
            wrapMode: Text.WordWrap
            maximumLineCount: 5
            elide: Text.ElideRight
            lineHeightMode: Text.FixedHeight
            lineHeight: 1.45 * 22
            size: 22
            weight: Tokens.weightSentence
        }
        Row {
            id: overviewSpecs
            objectName: "gameOverviewSpecs"
            x: 0
            y: 198 * body.unit
            width: 900 * body.unit
            spacing: 16 * body.unit
            OverviewSpec {
                objectName: "gameSpecStates"
                heading: Words.desktopSaveStatesLabel
                valueText: Page.stateCount > 0 ? Words.count(Page.stateCount) : Words.desktopNoneLabel
            }
            OverviewSpec {
                objectName: "gameSpecDiscs"
                heading: Words.bigPictureDiscLabel
                valueText: Words.count(Math.max(1, Page.discCount))
            }
            OverviewSpec {
                objectName: "gameSpecPatched"
                heading: Words.bigPicturePatchedLabel
                valueText: Page.patched ? Words.desktopInUseLabel : Words.desktopNoneLabel
                accentBorder: Page.patched
                accentValue: Page.patched
            }
            OverviewSpec {
                objectName: "gameSpecMedia"
                heading: Words.desktopDetailsLabel
                valueText: Page.mediaTiles.count > 0 ? Words.count(Page.mediaTiles.count) : Words.desktopDash
            }
        }
        Item {
            objectName: "gameOverviewArt"
            visible: Page.picture.length > 0
            x: (900 + 64) * body.unit
            width: 560 * body.unit
            height: 315 * body.unit
            Glow {
                objectName: "gameOverviewShadow"
                anchors.fill: parent
                radius: 18 * body.unit
                color: own.cardShadow
                blur: 24 * body.unit
                offsetY: 8 * body.unit
                pixelScale: body.pixelScale
            }
            RoundPicture {
                objectName: "gameOverviewPicture"
                anchors.fill: parent
                source: Page.picture
                radius: 18 * body.unit
                crop: true
                pixelScale: body.pixelScale
            }
            Rectangle {
                objectName: "gameOverviewClipDot"
                visible: Page.clip.length > 0
                x: 16 * body.unit
                y: 16 * body.unit
                width: 12 * body.unit
                height: 12 * body.unit
                radius: 6 * body.unit
                color: Tokens.accent
            }
        }
    }

    // Patch Save Isolation Active banner shown on States tab for soft-patched packages.
    Rectangle {
        id: isolationBanner
        objectName: "gameStatesIsolationBanner"
        visible: !body.inSubpage && Page.tab === Page.States && Page.patched
        x: body.margin
        y: 710 * body.unit
        width: isolationWords.implicitWidth + 44 * body.unit
        height: 32 * body.unit
        radius: 16 * body.unit
        color: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 0.16)
        border.width: body.unit
        border.color: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 0.45)
        Rectangle {
            x: 14 * body.unit
            y: (parent.height - height) / 2
            width: 8 * body.unit
            height: 8 * body.unit
            radius: 4 * body.unit
            color: Tokens.accent
        }
        Line {
            id: isolationWords
            unit: body.unit
            x: 30 * body.unit
            y: (parent.height - height) / 2
            text: Words.line([Words.bigPicturePatchedLabel, Words.desktopSaveStatesLabel])
            color: Tokens.textStrong
            size: 14
            weight: Font.DemiBold
        }
    }

    // The cards at the board's size between the margins, the row following the focus sideways; a card the row has carried past either end is not drawn (R-20261123-33).
    ListView {
        id: cards
        objectName: "gameCards"
        visible: !body.inSubpage && Page.tab === Page.States
        x: body.margin
        y: (isolationBanner.visible ? 756 : 748) * body.unit
        width: body.width - 2 * body.margin
        height: 265 * body.unit
        orientation: ListView.Horizontal
        spacing: 24 * body.unit
        interactive: false
        keyNavigationEnabled: false
        model: Page.cards
        delegate: CardSlot {}
        onVisibleChanged: {
            if (!cards.visible)
                return
            const item = (cards.currentItem as CardSlot)?.walk ?? (cards.itemAtIndex(0) as CardSlot)?.walk
            if (item)
                item.forceActiveFocus()
            else
                body.focusFirstPill(Qt.OtherFocusReason)
        }
    }

    // The words beside the empty card where the game has no state (EclipseGameNoState:69): 60 down, the row's gap and its own 24 after the card.
    Line {
        objectName: "gameNote"
        unit: body.unit
        visible: !body.inSubpage && Page.tab === Page.States && Page.note.length > 0
        x: cards.x + (316 + 24 + 24) * body.unit
        y: cards.y + 60 * body.unit
        width: 620 * body.unit
        text: Page.note
        color: Tokens.muted
        wrapMode: Text.WordWrap
        lineHeightMode: Text.FixedHeight
        lineHeight: 1.45 * 22
        size: 22
        weight: Tokens.weightSentence
    }

    // Media: horizontal tiles with top-right position count, or the muted note when empty (EclipseGameMedia:64-72).
    Line {
        objectName: "gameMediaPlace"
        unit: body.unit
        visible: mediaList.visible && mediaList.activeFocus && Page.rowPlace.length > 0
        boardLine: true
        x: body.width - body.margin - width
        y: 662 * body.unit
        text: Page.rowPlace
        color: Tokens.muted
        size: 20
        weight: Font.Normal
    }
    ListView {
        id: mediaList
        objectName: "gameMedia"
        visible: !body.inSubpage && Page.tab === Page.Media && Page.mediaNote.length === 0
        x: body.margin
        y: 748 * body.unit
        width: body.width - 2 * body.margin
        height: 239 * body.unit
        orientation: ListView.Horizontal
        spacing: 24 * body.unit
        interactive: false
        keyNavigationEnabled: false
        model: Page.mediaTiles
        delegate: MediaSlot {}
        onVisibleChanged: {
            if (!mediaList.visible)
                return
            const item = (mediaList.currentItem as MediaSlot)?.walk ?? (mediaList.itemAtIndex(0) as MediaSlot)?.walk
            if (item)
                item.forceActiveFocus()
            else
                body.focusFirstPill(Qt.OtherFocusReason)
        }
    }
    Line {
        objectName: "gameMediaNote"
        unit: body.unit
        visible: !body.inSubpage && Page.tab === Page.Media && Page.mediaNote.length > 0
        x: body.margin
        y: 748 * body.unit
        width: 900 * body.unit
        text: Page.mediaNote
        color: Tokens.muted
        wrapMode: Text.WordWrap
        lineHeightMode: Text.FixedHeight
        lineHeight: 1.5 * 24
        size: 24
        weight: Tokens.weightSentence
    }

    // Details, Options, Cheats and Package rows (EclipseGameDetails:64, EclipseGameOptions:64, EclipseGameCheats:64, EclipseGamePackage:41).
    FocusScope {
        id: rowsBox
        objectName: "gameRows"
        visible: body.inPackage || (!body.inSubpage && (Page.tab === Page.Details || Page.tab === Page.Options || Page.tab === Page.Cheats))
        x: body.margin
        y: (body.inPackage ? 300 : 748) * body.unit
        width: 900 * body.unit
        height: Math.min(boardRows.contentHeight, 350 * body.unit)
        onVisibleChanged: {
            if (!rowsBox.visible)
                return
            const at = body.inPackage ? Math.min(Math.max(Page.focusedContent, 0), Math.max(boardRows.count - 1, 0)) : 0
            boardRows.positionViewAtIndex(at, ListView.Contain)
            boardRows.currentIndex = at
            const item = (boardRows.currentItem as PageRowSlot)?.rowItem ?? (boardRows.itemAtIndex(at) as PageRowSlot)?.rowItem
            if (item)
                item.forceActiveFocus()
            else
                body.focusFirstPill(Qt.OtherFocusReason)
        }
        ListView {
            id: boardRows
            anchors.fill: parent
            orientation: ListView.Vertical
            spacing: 10 * body.unit
            interactive: false
            keyNavigationEnabled: false
            boundsBehavior: Flickable.StopAtBounds
            model: rowsBox.visible ? Page.boardRows : null
            delegate: PageRowSlot {}
        }
    }
    Column {
        objectName: "gameAside"
        visible: !body.inSubpage && rowsBox.visible && rowsBox.activeFocus && Page.rowPlace.length > 0
        x: 1060 * body.unit
        y: 752 * body.unit
        width: 764 * body.unit
        spacing: 14 * body.unit
        Line {
            objectName: "gameAsideWords"
            unit: body.unit
            width: parent.width
            text: Page.rowSentence
            color: ink.emptyAbout
            wrapMode: Text.WordWrap
            lineHeightMode: Text.FixedHeight
            lineHeight: 1.45 * 22
            size: 22
            weight: Tokens.weightSentence
        }
        Line {
            objectName: "gameAsidePlace"
            unit: body.unit
            boardLine: true
            text: Page.rowPlace
            color: Tokens.muted
            size: 20
            weight: Font.Normal
        }
    }

    // A card of the States tab: a state's (parts/StateCard.qml), reached and loaded, or the empty slot's, shown only (parts/EmptyCard.qml).
    component CardSlot: FocusScope {
        id: card
        required property int index
        required property string label
        required property string line
        required property string picture
        required property bool marked
        required property string badge
        required property int row
        readonly property Item walk: card.row >= 0 ? state : null
        readonly property bool resting: Page.note.length > 0
        Component.onCompleted: if (card.index === 0 && !body.inSubpage && Page.tab === Page.States && !cards.activeFocus && cards.currentIndex <= 0) { cards.currentIndex = 0; (card.row >= 0 ? state : body.firstPillItem)?.forceActiveFocus() }
        onActiveFocusChanged: {
            if (!card.activeFocus || card.row >= 0)
                return
            if (card.index > 0) {
                cards.currentIndex = card.index - 1
                cards.positionViewAtIndex(card.index - 1, ListView.Contain)
                const prior = (cards.currentItem as CardSlot)?.walk
                prior?.forceActiveFocus()
            } else {
                body.focusFirstPill(Qt.OtherFocusReason)
            }
        }
        width: card.row >= 0 ? state.width : empty.width
        height: card.row >= 0 ? state.height : empty.height
        visible: card.x - cards.contentX >= -0.5 && card.x - cards.contentX + card.width <= cards.width + 0.5
        StateCard {
            id: state
            objectName: "card." + card.index
            visible: card.row >= 0
            enabled: card.row >= 0
            unit: body.unit
            pixelScale: body.pixelScale
            controller: body.controller
            place: card.index
            label: card.label
            line: card.line
            picture: card.picture
            marked: card.marked
            badge: card.badge
            shadow: own.cardShadow
            ringGlow: ink.ringGlow
            onActivated: Actions.pageChoose(card.row)
            onActiveFocusChanged: {
                if (!state.activeFocus)
                    return
                cards.currentIndex = card.index
                cards.positionViewAtIndex(card.index, ListView.Contain)
                Actions.pageFocus(-1, card.row)
            }
            focus: true
            Keys.onLeftPressed: (event) => {
                if (card.index > 0) {
                    cards.currentIndex = card.index - 1
                    cards.positionViewAtIndex(card.index - 1, ListView.Contain)
                    const prev = (cards.currentItem as CardSlot)?.walk
                    prev?.forceActiveFocus(Qt.TabFocusReason)
                }
                event.accepted = true
            }
            Keys.onRightPressed: (event) => {
                if (card.index + 1 < cards.count) {
                    const prior = cards.currentIndex
                    cards.currentIndex = card.index + 1
                    const next = (cards.currentItem as CardSlot)?.walk
                    if (next) {
                        cards.positionViewAtIndex(card.index + 1, ListView.Contain)
                        next.forceActiveFocus(Qt.TabFocusReason)
                    } else {
                        cards.currentIndex = prior
                    }
                }
                event.accepted = true
            }
            Keys.onUpPressed: (event) => { body.focusFirstPill(Qt.TabFocusReason); event.accepted = true }
            Keys.onDownPressed: (event) => event.accepted = true
        }
        EmptyCard {
            id: empty
            objectName: "card." + card.index
            visible: card.row < 0
            unit: body.unit
            label: card.label
            line: card.resting ? own.restLine : ink.pillLine
            ink: card.resting ? own.restWords : ink.help
        }
    }

    // A tile of the Media tab (parts/MediaCard.qml): Left/Right walk sideways, A opens the viewer, Up goes to pills.
    component MediaSlot: FocusScope {
        id: mediaSlot
        required property int index
        required property string key
        required property string label
        required property string picture
        required property int row
        readonly property Item walk: mediaTile
        Component.onCompleted: if (mediaSlot.index === 0 && !body.inSubpage && Page.tab === Page.Media && !mediaList.activeFocus && mediaList.currentIndex <= 0) { mediaList.currentIndex = 0; mediaTile.forceActiveFocus() }
        width: mediaTile.width
        height: mediaTile.height
        visible: mediaSlot.x - mediaList.contentX >= -0.5 && mediaSlot.x - mediaList.contentX + mediaSlot.width <= mediaList.width + 0.5
        MediaCard {
            id: mediaTile
            objectName: "media." + mediaSlot.index
            unit: body.unit
            pixelScale: body.pixelScale
            controller: body.controller
            place: mediaSlot.index
            label: mediaSlot.label
            picture: mediaSlot.picture
            shadow: own.cardShadow
            ringGlow: ink.ringGlow
            onActivated: Actions.pageChoose(mediaSlot.row)
            onActiveFocusChanged: {
                if (!mediaTile.activeFocus)
                    return
                mediaList.currentIndex = mediaSlot.index
                mediaList.positionViewAtIndex(mediaSlot.index, ListView.Contain)
                Actions.pageFocus(-1, mediaSlot.row)
            }
            focus: true
            Keys.onLeftPressed: (event) => {
                if (mediaSlot.index > 0) {
                    mediaList.positionViewAtIndex(mediaSlot.index - 1, ListView.Contain)
                    mediaList.currentIndex = mediaSlot.index - 1
                    const prev = (mediaList.currentItem as MediaSlot)?.walk
                    prev?.forceActiveFocus(Qt.TabFocusReason)
                }
                event.accepted = true
            }
            Keys.onRightPressed: (event) => {
                if (mediaSlot.index + 1 < mediaList.count) {
                    mediaList.positionViewAtIndex(mediaSlot.index + 1, ListView.Contain)
                    mediaList.currentIndex = mediaSlot.index + 1
                    const next = (mediaList.currentItem as MediaSlot)?.walk
                    next?.forceActiveFocus(Qt.TabFocusReason)
                }
                event.accepted = true
            }
            Keys.onUpPressed: (event) => { body.focusFirstPill(Qt.TabFocusReason); event.accepted = true }
            Keys.onDownPressed: (event) => event.accepted = true
        }
    }

    // A row of Details, Options, Cheats or Package (parts/PageRow.qml): scrolls in its window without clipping glow.
    component PageRowSlot: FocusScope {
        id: rowSlot
        required property int index
        required property string key
        required property string label
        required property string value
        required property bool steps
        required property bool opens
        required property bool isSwitch
        required property bool switchOn
        required property string sentence
        required property int row
        readonly property Item rowItem: pageRow
        width: boardRows.width
        height: pageRow.height
        visible: rowSlot.y - boardRows.contentY >= -0.5 && rowSlot.y - boardRows.contentY + rowSlot.height <= boardRows.height + 0.5
        Component.onCompleted: if (rowSlot.index === (Page.subpage === Page.Package ? Page.focusedContent : 0) && rowsBox.visible && !boardRows.activeFocus) { boardRows.currentIndex = rowSlot.index; pageRow.forceActiveFocus() }
        PageRow {
            id: pageRow
            focus: true
            unit: body.unit
            controller: body.controller
            pixelScale: body.pixelScale
            width: parent.width
            index: rowSlot.index
            label: rowSlot.label
            value: rowSlot.value
            steps: rowSlot.steps
            opens: rowSlot.opens
            isSwitch: rowSlot.isSwitch
            switchOn: rowSlot.switchOn
            onActivated: rowSlot.steps ? Actions.pageStep(rowSlot.row, 1) : Actions.pageChoose(rowSlot.row)
            onStepped: (by) => {
                pageRow.forceActiveFocus()
                Actions.pageStep(rowSlot.row, by)
            }
            onActiveFocusChanged: {
                if (!pageRow.activeFocus)
                    return
                boardRows.currentIndex = rowSlot.index
                boardRows.positionViewAtIndex(rowSlot.index, ListView.Contain)
                Actions.pageFocus(-1, rowSlot.row)
            }
            Keys.onUpPressed: (event) => {
                if (rowSlot.index > 0) {
                    boardRows.positionViewAtIndex(rowSlot.index - 1, ListView.Contain)
                    boardRows.currentIndex = rowSlot.index - 1
                    const prev = (boardRows.currentItem as PageRowSlot)?.rowItem
                    prev?.forceActiveFocus(Qt.TabFocusReason)
                } else if (body.inPackage) {
                    body.focusTrail()
                } else {
                    body.focusFirstPill(Qt.TabFocusReason)
                }
                event.accepted = true
            }
            Keys.onDownPressed: (event) => {
                if (rowSlot.index + 1 < boardRows.count) {
                    boardRows.positionViewAtIndex(rowSlot.index + 1, ListView.Contain)
                    boardRows.currentIndex = rowSlot.index + 1
                    const next = (boardRows.currentItem as PageRowSlot)?.rowItem
                    next?.forceActiveFocus(Qt.TabFocusReason)
                }
                event.accepted = true
            }
            Keys.onLeftPressed: (event) => {
                if (rowSlot.steps || rowSlot.isSwitch)
                    Actions.pageStep(rowSlot.row, -1)
                event.accepted = true
            }
            Keys.onRightPressed: (event) => {
                if (rowSlot.steps || rowSlot.isSwitch)
                    Actions.pageStep(rowSlot.row, 1)
                event.accepted = true
            }
        }
    }
}
