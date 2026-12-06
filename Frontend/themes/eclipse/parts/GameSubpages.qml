pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Theme

// Deeper subpages for Eclipse 2.0 Game screen: Edit Details, Cover Art picker, and Scrape This Game dialog.
Item {
    id: subpages
    required property real unit
    required property real pixelScale
    required property real margin
    required property var controller
    required property bool inEdit
    required property bool inCover
    required property bool inScrape
    required property bool trailActiveFocus
    readonly property bool editActiveFocus: editBox.activeFocus
    readonly property bool coverActiveFocus: coverBox.activeFocus
    readonly property bool scrapeActiveFocus: scrapeBox.activeFocus
    readonly property Item focusedEditItem: (editRows.itemAt(Page.focusedContent) as EditRowSlot)?.rowItem ?? (editRows.itemAt(0) as EditRowSlot)?.rowItem ?? null
    readonly property Item focusedCoverItem: (coverGrid.currentItem as CoverSlot)?.walk ?? (coverGrid.itemAtIndex(Page.focusedContent) as CoverSlot)?.walk ?? (coverGrid.itemAtIndex(0) as CoverSlot)?.walk ?? null
    readonly property Item focusedScrapeItem: (scrapeList.currentItem as ScrapeSlot)?.rowItem ?? (scrapeList.itemAtIndex(0) as ScrapeSlot)?.rowItem ?? null
    signal focusTrail()
    signal focusEdit(int at, int reason)
    signal focusCover(int at, int reason)
    signal focusScrape(int reason)

    anchors.fill: parent

    Ink {
        id: ink
    }
    GameInk {
        id: own
    }

    onFocusEdit: (at, reason) => {
        const idx = Math.min(Math.max(at, 0), Math.max(editRows.count - 1, 0))
        const item = (editRows.itemAt(idx) as EditRowSlot)?.rowItem ?? (editRows.itemAt(0) as EditRowSlot)?.rowItem
        item?.forceActiveFocus(reason)
    }

    onFocusCover: (at, reason) => {
        const idx = Math.min(Math.max(at, 0), Math.max(coverGrid.count - 1, 0))
        coverGrid.positionViewAtIndex(idx, GridView.Contain)
        coverGrid.currentIndex = idx
        const item = (coverGrid.currentItem as CoverSlot)?.walk ?? (coverGrid.itemAtIndex(idx) as CoverSlot)?.walk
        item?.forceActiveFocus(reason)
    }

    onFocusScrape: (reason) => {
        scrapeList.positionViewAtIndex(0, ListView.Contain)
        scrapeList.currentIndex = 0
        const item = (scrapeList.currentItem as ScrapeSlot)?.rowItem ?? (scrapeList.itemAtIndex(0) as ScrapeSlot)?.rowItem
        item?.forceActiveFocus(reason)
    }

    // Edit Details: two 840px columns of 9 rows each (EclipseGameEdit:43-68, R-20261116-32).
    FocusScope {
        id: editBox
        objectName: "editRows"
        visible: subpages.inEdit
        x: subpages.margin
        y: 268 * subpages.unit
        width: 1728 * subpages.unit
        height: 638 * subpages.unit
        onVisibleChanged: if (editBox.visible) ((editRows.itemAt(Page.focusedContent) as EditRowSlot)?.rowItem ?? (editRows.itemAt(0) as EditRowSlot)?.rowItem)?.forceActiveFocus()
        Repeater {
            id: editRows
            model: subpages.inEdit ? Page.boardRows : null
            delegate: EditRowSlot {}
        }
    }

    // Cover Art: 4-column grid on left and 584px preview aside on right (EclipseGameCover:43-57).
    FocusScope {
        id: coverBox
        objectName: "coverBox"
        readonly property real gridColumns: 4
        visible: subpages.inCover
        anchors.fill: parent
        onVisibleChanged: if (coverBox.visible) ((coverGrid.currentItem as CoverSlot)?.walk ?? (coverGrid.itemAtIndex(0) as CoverSlot)?.walk)?.forceActiveFocus()
        GridView {
            id: coverGrid
            objectName: "coverGrid"
            x: subpages.margin
            y: 280 * subpages.unit
            width: coverBox.gridColumns * coverGrid.cellWidth
            height: 731 * subpages.unit
            cellWidth: 270 * subpages.unit
            cellHeight: 365.4 * subpages.unit
            interactive: false
            keyNavigationEnabled: false
            boundsBehavior: Flickable.StopAtBounds
            model: subpages.inCover ? Page.rows : null
            delegate: CoverSlot {}
        }
        Rectangle {
            id: coverAside
            objectName: "coverAside"
            x: 1240 * subpages.unit
            y: 268 * subpages.unit
            width: 584 * subpages.unit
            height: coverAsideCol.height + 72 * subpages.unit
            radius: 28 * subpages.unit
            color: Tokens.inputSurface
            border.width: subpages.unit
            border.color: ink.plateEdge
            Column {
                id: coverAsideCol
                x: 36 * subpages.unit
                y: 36 * subpages.unit
                width: 512 * subpages.unit
                spacing: 22 * subpages.unit
                Item {
                    objectName: "coverPreviewBox"
                    width: 512 * subpages.unit
                    height: 440 * subpages.unit
                    Rectangle {
                        anchors.fill: parent
                        radius: 18 * subpages.unit
                        color: Tokens.surfaceRaised
                    }
                    RoundPicture {
                        objectName: "coverPreviewPicture"
                        anchors.fill: parent
                        visible: ((coverGrid.currentItem as CoverSlot)?.picture ?? "").length > 0
                        source: (coverGrid.currentItem as CoverSlot)?.picture ?? ""
                        radius: 18 * subpages.unit
                        crop: true
                        pixelScale: subpages.pixelScale
                    }
                }
                Line {
                    objectName: "coverPreviewTitle"
                    unit: subpages.unit
                    width: 512 * subpages.unit
                    boardLine: true
                    text: (coverGrid.currentItem as CoverSlot)?.label ?? ""
                    color: Tokens.textStrong
                    size: 30
                    weight: Tokens.weightTitle
                    wrapMode: Text.WordWrap
                }
                Line {
                    objectName: "coverPreviewSubtitle"
                    unit: subpages.unit
                    width: 512 * subpages.unit
                    boardLine: true
                    text: Page.rowSentence
                    color: Tokens.muted
                    size: 20
                    weight: Font.Normal
                    elide: Text.ElideRight
                }
            }
        }
    }

    // Scrape This Game: centered 960px dialog card with intro/status and match/action pills (EclipseGameScrape:43-53).
    FocusScope {
        id: scrapeBox
        objectName: "scrapeBox"
        visible: subpages.inScrape
        anchors.fill: parent
        onVisibleChanged: if (scrapeBox.visible) ((scrapeList.currentItem as ScrapeSlot)?.rowItem ?? (scrapeList.itemAtIndex(0) as ScrapeSlot)?.rowItem)?.forceActiveFocus()
        Glow {
            objectName: "scrapeShadow"
            x: scrapeCard.x
            y: scrapeCard.y
            width: scrapeCard.width
            height: scrapeCard.height
            radius: 32 * subpages.unit
            color: own.dialogShadow
            blur: 90 * subpages.unit
            offsetY: 30 * subpages.unit
            pixelScale: subpages.pixelScale
        }
        Rectangle {
            id: scrapeCard
            objectName: "scrapeCard"
            x: 480 * subpages.unit
            y: 300 * subpages.unit
            width: 960 * subpages.unit
            height: Math.min(760 * subpages.unit, scrapeIntro.height + 22 * subpages.unit + scrapeList.contentHeight + 88 * subpages.unit)
            radius: 32 * subpages.unit
            color: Tokens.inputSurface
            border.width: subpages.unit
            border.color: ink.plateEdge
            Line {
                id: scrapeIntro
                objectName: "scrapeIntro"
                unit: subpages.unit
                x: 44 * subpages.unit
                y: 44 * subpages.unit
                width: 872 * subpages.unit
                text: Page.rowSentence
                color: ink.help
                wrapMode: Text.WordWrap
                lineHeightMode: Text.FixedHeight
                lineHeight: 1.45 * 24
                size: 24
                weight: Font.Normal
            }
            ListView {
                id: scrapeList
                objectName: "scrapeList"
                x: 44 * subpages.unit
                y: scrapeIntro.y + scrapeIntro.height + 22 * subpages.unit
                width: 872 * subpages.unit
                height: Math.max(0, scrapeCard.height - y - 44 * subpages.unit)
                spacing: 6 * subpages.unit
                interactive: false
                keyNavigationEnabled: false
                boundsBehavior: Flickable.StopAtBounds
                model: subpages.inScrape ? Page.boardRows : null
                delegate: ScrapeSlot {}
                onCountChanged: if (subpages.inScrape && count > 0 && !subpages.trailActiveFocus) {
                    scrapeList.positionViewAtIndex(0, ListView.Contain)
                    scrapeList.currentIndex = 0
                    const item = (scrapeList.currentItem as ScrapeSlot)?.rowItem ?? (scrapeList.itemAtIndex(0) as ScrapeSlot)?.rowItem
                    item?.forceActiveFocus()
                }
            }
        }
    }

    // One row of Edit Details' two 9-row columns (EclipseGameEdit:43-68, R-20261116-32).
    component EditRowSlot: FocusScope {
        id: editSlot
        required property int index
        required property string key
        required property string label
        required property string value
        required property bool steps
        required property bool opens
        required property bool isSwitch
        required property bool switchOn
        required property bool editable
        required property bool separated
        required property string sentence
        required property int row
        readonly property Item rowItem: editRow
        x: (editSlot.index < 9 ? 0 : 888) * subpages.unit
        y: (editSlot.index % 9) * 72 * subpages.unit
        width: 840 * subpages.unit
        height: editRow.height
        Component.onCompleted: if (editSlot.index === Math.min(Math.max(Page.focusedContent, 0), 17) && editBox.visible && !editBox.activeFocus) editRow.forceActiveFocus()
        PageRow {
            id: editRow
            focus: true
            unit: subpages.unit
            controller: subpages.controller
            pixelScale: subpages.pixelScale
            width: parent.width
            index: editSlot.index
            label: editSlot.label
            value: editSlot.value
            steps: editSlot.steps
            opens: editSlot.opens
            isSwitch: editSlot.isSwitch
            switchOn: editSlot.switchOn
            editable: editSlot.editable
            onActivated: Actions.pageChoose(editSlot.row)
            onStepped: (by) => {
                editRow.forceActiveFocus()
                Actions.pageStep(editSlot.row, by)
            }
            onActiveFocusChanged: if (editRow.activeFocus) Actions.pageFocus(-1, editSlot.row)
            Keys.onUpPressed: (event) => {
                if (editSlot.index > 0) {
                    (editRows.itemAt(editSlot.index - 1) as EditRowSlot)?.rowItem?.forceActiveFocus(Qt.TabFocusReason)
                } else {
                    subpages.focusTrail()
                }
                event.accepted = true
            }
            Keys.onDownPressed: (event) => {
                if (editSlot.index + 1 < editRows.count)
                    (editRows.itemAt(editSlot.index + 1) as EditRowSlot)?.rowItem?.forceActiveFocus(Qt.TabFocusReason)
                event.accepted = true
            }
            Keys.onLeftPressed: (event) => {
                if (editSlot.steps) {
                    Actions.pageStep(editSlot.row, -1)
                } else if (editSlot.index >= 9) {
                    (editRows.itemAt(editSlot.index - 9) as EditRowSlot)?.rowItem?.forceActiveFocus(Qt.TabFocusReason)
                }
                event.accepted = true
            }
            Keys.onRightPressed: (event) => {
                if (editSlot.steps) {
                    Actions.pageStep(editSlot.row, 1)
                } else if (editSlot.index + 9 < editRows.count) {
                    (editRows.itemAt(editSlot.index + 9) as EditRowSlot)?.rowItem?.forceActiveFocus(Qt.TabFocusReason)
                }
                event.accepted = true
            }
        }
    }

    // One tile of Cover Art's 4-column grid (EclipseGameCover:43-52).
    component CoverSlot: FocusScope {
        id: coverSlot
        required property int index
        required property string key
        required property string label
        required property string line
        required property string picture
        required property bool marked
        readonly property Item walk: coverCard
        width: coverGrid.cellWidth
        height: coverGrid.cellHeight
        visible: coverSlot.y - coverGrid.contentY >= -0.5 && coverSlot.y - coverGrid.contentY + coverCard.height <= coverGrid.height + 0.5
        Component.onCompleted: if (coverSlot.index === Math.min(Math.max(Page.focusedContent, 0), Math.max(coverGrid.count - 1, 0)) && coverBox.visible && !coverGrid.activeFocus) { coverGrid.currentIndex = coverSlot.index; coverCard.forceActiveFocus() }
        CoverCard {
            id: coverCard
            focus: true
            unit: subpages.unit
            controller: subpages.controller
            pixelScale: subpages.pixelScale
            index: coverSlot.index
            label: coverSlot.label
            picture: coverSlot.picture
            marked: coverSlot.marked
            badge: coverSlot.line
            shadow: own.cardShadow
            ringGlow: ink.ringGlow
            onActivated: Actions.pageChoose(coverSlot.index)
            onActiveFocusChanged: {
                if (!coverCard.activeFocus)
                    return
                coverGrid.currentIndex = coverSlot.index
                coverGrid.positionViewAtIndex(coverSlot.index, GridView.Contain)
                Actions.pageFocus(-1, coverSlot.index)
            }
            Keys.onLeftPressed: (event) => {
                if (coverSlot.index > 0) {
                    coverGrid.positionViewAtIndex(coverSlot.index - 1, GridView.Contain)
                    coverGrid.currentIndex = coverSlot.index - 1
                    const prev = (coverGrid.currentItem as CoverSlot)?.walk
                    prev?.forceActiveFocus(Qt.TabFocusReason)
                }
                event.accepted = true
            }
            Keys.onRightPressed: (event) => {
                if (coverSlot.index + 1 < coverGrid.count) {
                    coverGrid.positionViewAtIndex(coverSlot.index + 1, GridView.Contain)
                    coverGrid.currentIndex = coverSlot.index + 1
                    const next = (coverGrid.currentItem as CoverSlot)?.walk
                    next?.forceActiveFocus(Qt.TabFocusReason)
                }
                event.accepted = true
            }
            Keys.onUpPressed: (event) => {
                if (coverSlot.index >= 4) {
                    coverGrid.positionViewAtIndex(coverSlot.index - 4, GridView.Contain)
                    coverGrid.currentIndex = coverSlot.index - 4
                    const above = (coverGrid.currentItem as CoverSlot)?.walk
                    above?.forceActiveFocus(Qt.TabFocusReason)
                } else {
                    subpages.focusTrail()
                }
                event.accepted = true
            }
            Keys.onDownPressed: (event) => {
                const target = coverSlot.index + 4
                if (target < coverGrid.count) {
                    coverGrid.positionViewAtIndex(target, GridView.Contain)
                    coverGrid.currentIndex = target
                    const below = (coverGrid.currentItem as CoverSlot)?.walk
                    below?.forceActiveFocus(Qt.TabFocusReason)
                }
                event.accepted = true
            }
        }
    }

    // One match or action row of Scrape This Game's dialog card (EclipseGameScrape:46-52).
    component ScrapeSlot: FocusScope {
        id: scrapeSlot
        required property int index
        required property string key
        required property string label
        required property bool separated
        required property int row
        readonly property Item rowItem: scrapeRow
        readonly property real topGap: scrapeSlot.separated ? 18 * subpages.unit : 0
        width: scrapeList.width
        height: scrapeRow.height + scrapeSlot.topGap
        visible: scrapeSlot.y - scrapeList.contentY >= -0.5 && scrapeSlot.y - scrapeList.contentY + scrapeSlot.height <= scrapeList.height + 0.5
        Component.onCompleted: if (scrapeSlot.index === 0 && scrapeBox.visible && !scrapeList.activeFocus) { scrapeList.currentIndex = 0; scrapeRow.forceActiveFocus() }
        ScrapeRow {
            id: scrapeRow
            focus: true
            y: scrapeSlot.topGap
            unit: subpages.unit
            controller: subpages.controller
            pixelScale: subpages.pixelScale
            index: scrapeSlot.index
            label: scrapeSlot.label
            ringColor: own.matchRing
            glowColor: own.matchGlow
            onActivated: Actions.pageChoose(scrapeSlot.row)
            onActiveFocusChanged: {
                if (!scrapeRow.activeFocus)
                    return
                scrapeList.currentIndex = scrapeSlot.index
                scrapeList.positionViewAtIndex(scrapeSlot.index, ListView.Contain)
                Actions.pageFocus(-1, scrapeSlot.row)
            }
            Keys.onUpPressed: (event) => {
                if (scrapeSlot.index > 0) {
                    scrapeList.positionViewAtIndex(scrapeSlot.index - 1, ListView.Contain)
                    scrapeList.currentIndex = scrapeSlot.index - 1
                    const prev = (scrapeList.currentItem as ScrapeSlot)?.rowItem
                    prev?.forceActiveFocus(Qt.TabFocusReason)
                } else {
                    subpages.focusTrail()
                }
                event.accepted = true
            }
            Keys.onDownPressed: (event) => {
                if (scrapeSlot.index + 1 < scrapeList.count) {
                    scrapeList.positionViewAtIndex(scrapeSlot.index + 1, ListView.Contain)
                    scrapeList.currentIndex = scrapeSlot.index + 1
                    const next = (scrapeList.currentItem as ScrapeSlot)?.rowItem
                    next?.forceActiveFocus(Qt.TabFocusReason)
                }
                event.accepted = true
            }
            Keys.onLeftPressed: (event) => event.accepted = true
            Keys.onRightPressed: (event) => event.accepted = true
        }
    }
}
