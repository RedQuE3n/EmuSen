pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Theme
import "../parts"

// Eclipse's game page and all six inner pages as their boards draw them (EclipseGame*.dc.html; EmuSen_Qt.md §3.4.12).
ThemeScreen {
    id: screen
    objectName: "gameScreen"
    role: ThemeScreen.Game
    // All six tabs and all six deeper pages; questions and typing keyboard stay the program's (1.19).
    pageSections: (1 << Page.Overview) | (1 << Page.States) | (1 << Page.Media) | (1 << Page.Details) | (1 << Page.Options) | (1 << Page.Cheats)
    pageSubpages: (1 << Page.Package) | (1 << Page.Edit) | (1 << Page.Cover) | (1 << Page.Scrape) | (1 << Page.Viewer) | (1 << Page.Crop)
    // Where the focus starts: the deeper page's focused item, the tab's content (cards, media or rows), else the first button.
    focusItems: [
        Page.subpage === Page.Package
            ? (tabsBody.focusedRowItem ?? null)
            : Page.subpage === Page.Edit
                ? (subpages.focusedEditItem ?? null)
                : Page.subpage === Page.Cover
                    ? (subpages.focusedCoverItem ?? null)
                    : Page.subpage === Page.Scrape
                        ? (subpages.focusedScrapeItem ?? null)
                        : Page.subpage === Page.Viewer
                            ? viewerAndCrop.viewerFocusItem
                            : Page.subpage === Page.Crop
                                ? (viewerAndCrop.focusedCropItem ?? null)
                                : Page.tab === Page.States
                                    ? (tabsBody.focusedCardItem ?? (pills.itemAt(0) as PillSlot)?.walk ?? null)
                                    : Page.tab === Page.Media
                                        ? (tabsBody.focusedMediaItem ?? (pills.itemAt(0) as PillSlot)?.walk ?? null)
                                        : (Page.tab === Page.Details || Page.tab === Page.Options || Page.tab === Page.Cheats)
                                            ? (tabsBody.firstRowItem ?? (pills.itemAt(0) as PillSlot)?.walk ?? null)
                                            : ((pills.itemAt(0) as PillSlot)?.walk ?? null)
    ]
    NormalizedCanvas {
        id: canvas
        objectName: "gameCanvas"
        FocusScope {
            id: root
            objectName: "game"
            anchors.fill: parent
            focus: true
            // A board pixel in canvas units, Board's.
            readonly property real px: design.unit
            // The board's left margin, a constant of the design (EclipseGame:26, 42, 55, 64, 86).
            readonly property real margin: 96 * root.px
            readonly property int shownSubpage: Page.subpage
            readonly property bool inPackage: Page.subpage === Page.Package
            readonly property bool inEdit: Page.subpage === Page.Edit
            readonly property bool inCover: Page.subpage === Page.Cover
            readonly property bool inScrape: Page.subpage === Page.Scrape
            readonly property bool inViewer: Page.subpage === Page.Viewer
            readonly property bool inCrop: Page.subpage === Page.Crop
            readonly property bool inSubpage: Page.subpage !== Page.None
            readonly property bool inHeaderSubpage: root.inSubpage && !root.inViewer
            readonly property int shownTab: Page.tab
            // The help in the boards' words where they draw it, else the program's for the focus.
            readonly property int helpKind: Page.boardHelp >= 0 ? Page.boardHelp : Page.help
            readonly property var helpEntries: root.helpKind === Help.PageOption
                ? Help.entries(root.helpKind, { defaultable: Page.defaultable })
                : root.helpKind === Help.PageMedia
                    ? Help.entries(root.helpKind, { defaultable: Page.coverable })
                    : Help.entries(root.helpKind)
            signal focusFirstPill(int reason)
            onFocusFirstPill: (reason) => (pills.itemAt(0) as PillSlot)?.walk?.forceActiveFocus(reason)
            signal focusTrail()
            onFocusTrail: (trail.links.itemAt(trail.links.count - 2) as Row)?.children[0]?.forceActiveFocus(Qt.TabFocusReason)
            onShownSubpageChanged: {
                if (root.inPackage) {
                    tabsBody.focusPackageRow(Page.focusedContent)
                } else if (root.inEdit) {
                    subpages.focusEdit(Page.focusedContent, Qt.OtherFocusReason)
                } else if (root.inCover) {
                    subpages.focusCover(Page.focusedContent, Qt.OtherFocusReason)
                } else if (root.inScrape) {
                    subpages.focusScrape(Qt.OtherFocusReason)
                } else if (root.inViewer) {
                    viewerAndCrop.focusViewer()
                } else if (root.inCrop) {
                    viewerAndCrop.focusCrop(Page.focusedContent, Qt.OtherFocusReason)
                } else if (tabsBody.rowsVisible) {
                    tabsBody.focusFirstRow(Qt.OtherFocusReason)
                } else if (Page.tab === Page.Media) {
                    tabsBody.focusCurrentMedia()
                }
            }
            onShownTabChanged: {
                if (root.inSubpage)
                    return
                if (tabsBody.rowsVisible) {
                    tabsBody.focusFirstRow(Qt.OtherFocusReason)
                } else if (Page.tab === Page.Media) {
                    tabsBody.focusFirstMedia()
                }
            }
            Board {
                id: design
                designHeight: canvas.designHeight
            }
            Ink {
                id: ink
            }
            GamesInk {
                id: gamesInk
            }
            GameInk {
                id: own
            }
            // The game's hues for the board's fields and the disc (parts/ArtHues.qml; R-20261115-27, -28).
            ArtHues {
                id: hues
                key: Page.key
            }
            FieldInk { id: field0; board: ink.field0; hue: hues.hues.length > 0 ? hues.hues[0] : NaN }
            FieldInk { id: field1; board: ink.field1; hue: hues.hues.length > 0 ? hues.hues[1] : NaN }
            FieldInk { id: field3; board: ink.field3; hue: hues.hues.length > 0 ? hues.hues[0] : NaN }
            // The ground and the board's three blurred fields, each at its place, size, turn, blur and opacity (EclipseGame:17-21).
            Backdrop {
                objectName: "gameBackdrop"
                visible: !root.inSubpage
                anchors.fill: parent
                ground: ink.ground
                pixelScale: canvas.unit
                fields: [
                    BackdropField { x: 980 * root.px; y: -160 * root.px; width: 980 * root.px; height: 800 * root.px; color: field0.color; blur: 90 * root.px; opacity: 0.85 },
                    BackdropField { x: 1340 * root.px; y: 260 * root.px; width: 760 * root.px; height: 700 * root.px; color: field1.color; blur: 110 * root.px; opacity: 0.9 },
                    BackdropField { x: 1180 * root.px; y: 210 * root.px; width: 640 * root.px; height: 46 * root.px; corner: 40 * root.px; color: field3.color; blur: 22 * root.px; opacity: 0.55; rotation: -18 }
                ]
            }
            // The deeper pages' dark ground and two top-right fields (EclipseGamePackage/Edit/Cover/Scrape/Crop:17-19).
            Backdrop {
                objectName: "packageBackdrop"
                visible: root.inHeaderSubpage
                anchors.fill: parent
                ground: Tokens.surface
                pixelScale: canvas.unit
                fields: [
                    BackdropField { x: 1240 * root.px; y: -420 * root.px; width: 900 * root.px; height: 720 * root.px; color: field0.color; blur: 110 * root.px; opacity: 0.5 },
                    BackdropField { x: 1500 * root.px; y: -200 * root.px; width: 700 * root.px; height: 600 * root.px; color: field1.color; blur: 120 * root.px; opacity: 0.55 }
                ]
            }
            // Media Viewer's pure black ground; transparent while the host plays a clip behind it (EclipseGameViewer:17).
            Rectangle {
                objectName: "viewerBackdrop"
                visible: root.inViewer && Page.viewKind !== 1
                anchors.fill: parent
                color: Tokens.voidFill
            }
            // Eclipse 2.0 60%-height Fanart backdrop with ambient dark readability vignette.
            Item {
                id: fanartBackdrop
                objectName: "gameFanartBackdrop"
                readonly property bool backdrop: true
                visible: !root.inSubpage
                x: 0
                y: 0
                width: root.width
                height: root.height * 0.60
                clip: true
                readonly property string artSource: Page.hero.length > 0 ? Page.hero : Page.picture
                Image {
                    id: fanartImage
                    objectName: "gameFanartImage"
                    anchors.fill: parent
                    visible: fanartBackdrop.artSource.length > 0
                    source: fanartBackdrop.artSource
                    fillMode: Image.PreserveAspectCrop
                    opacity: 0.42
                    asynchronous: true
                }
                Rectangle {
                    anchors.fill: parent
                    gradient: Gradient {
                        orientation: Gradient.Vertical
                        GradientStop { position: 0.0; color: Qt.rgba(Tokens.surface.r, Tokens.surface.g, Tokens.surface.b, 0.36) }
                        GradientStop { position: 0.55; color: Qt.rgba(Tokens.surface.r, Tokens.surface.g, Tokens.surface.b, 0.68) }
                        GradientStop { position: 1.0; color: Tokens.surface }
                    }
                }
                Rectangle {
                    anchors.fill: parent
                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0.0; color: Qt.rgba(Tokens.surface.r, Tokens.surface.g, Tokens.surface.b, 0.88) }
                        GradientStop { position: 0.52; color: Qt.rgba(Tokens.surface.r, Tokens.surface.g, Tokens.surface.b, 0.46) }
                        GradientStop { position: 1.0; color: Qt.rgba(Tokens.surface.r, Tokens.surface.g, Tokens.surface.b, 0.24) }
                    }
                }
            }
            Frame {
                id: frame
                anchors.fill: parent
                surfaceDrawn: false
                padFamily: Device.family
                // The help line below draws the entries; the frame keeps their actions, X's and Y's and Start's.
                helpShown: false
                focus: true
                controller.navigationShown: false
                help: root.helpEntries
                Connections {
                    target: frame.controller
                    function onActionInvoked(key) { Actions.pageDeclared(key) }
                    function onBackDeclined() { Actions.pageBack() }
                }
                Item {
                    x: -frame.safeX
                    y: -frame.safeY
                    width: root.width
                    height: root.height
                    // The header: the mark, the trail, and the status on its glass (EclipseGame:26-40, EclipseGamePackage:20-36).
                    Brand {
                        id: brand
                        objectName: "gameBrand"
                        visible: !root.inViewer
                        unit: root.px
                        named: false
                        x: root.margin
                        y: 80 * root.px - height / 2
                    }
                    Trail {
                        id: trail
                        visible: !root.inViewer
                        unit: root.px
                        controller: frame.controller
                        words: Page.trail
                        slash: gamesInk.slash
                        x: brand.x + brand.width + 28 * root.px
                        y: 80 * root.px - height / 2
                        onChosen: (index) => index === 0 ? Actions.openSection(Page.trailSection) : index === 1 ? Actions.openConsole(Page.console) : Actions.pageBack()
                        onDownward: {
                            if (root.inPackage) {
                                tabsBody.focusFirstRow(Qt.TabFocusReason)
                            } else if (root.inEdit) {
                                subpages.focusEdit(0, Qt.TabFocusReason)
                            } else if (root.inCover) {
                                subpages.focusCover(0, Qt.TabFocusReason)
                            } else if (root.inScrape) {
                                subpages.focusScrape(Qt.TabFocusReason)
                            } else if (root.inCrop) {
                                viewerAndCrop.focusCrop(0, Qt.TabFocusReason)
                            } else {
                                root.focusFirstPill(Qt.TabFocusReason)
                            }
                        }
                    }
                    Status {
                        objectName: "gameStatus"
                        visible: !root.inViewer
                        unit: root.px
                        controller: frame.controller
                        searchable: false
                        battery: true
                        glassColor: ink.glass
                        pixelScale: canvas.unit
                        x: root.width - root.margin - width
                        y: 80 * root.px - height / 2
                    }
                    // The deeper pages' heading and optional subtitle (EclipseGamePackage/Edit/Cover/Scrape/Crop:39-42).
                    Item {
                        id: pkgTitleLine
                        objectName: "packageTitleLine"
                        visible: root.inHeaderSubpage
                        x: root.margin
                        y: 150 * root.px
                        width: 1100 * root.px
                        height: pkgTitle.lineCount * pkgTitle.lineHeight * root.px
                    }
                    Line {
                        id: pkgTitle
                        objectName: "packageTitle"
                        visible: root.inHeaderSubpage
                        unit: root.px
                        x: root.margin
                        y: pkgTitleLine.y + (pkgTitleLine.height - height) / 2
                        width: 1100 * root.px
                        text: Page.subpageTitle
                        color: Tokens.textStrong
                        elide: Text.ElideRight
                        lineHeightMode: Text.FixedHeight
                        lineHeight: 1.06 * 56
                        size: 56
                        weight: Tokens.weightTitle
                        spacing: -0.01 * 56
                    }
                    Line {
                        id: pkgSubtitle
                        objectName: "packageSubtitle"
                        visible: root.inHeaderSubpage && Page.subpageSubtitle.length > 0
                        unit: root.px
                        x: root.margin
                        y: pkgTitleLine.y + pkgTitleLine.height + 10 * root.px
                        width: 1100 * root.px
                        text: Page.subpageSubtitle
                        color: ink.emptyAbout
                        wrapMode: Text.WordWrap
                        lineHeightMode: Text.FixedHeight
                        lineHeight: 1.45 * 22
                        size: 22
                        weight: Tokens.weightSentence
                    }
                    // The game's column: console planet + kicker, title lockup, meta line and pills (Eclipse 2.0 hero).
                    Rectangle {
                        id: consolePlanet
                        objectName: "gameConsolePlanet"
                        visible: !root.inSubpage && Page.kicker.length > 0
                        x: root.margin
                        y: 192 * root.px
                        width: 18 * root.px
                        height: 18 * root.px
                        radius: 9 * root.px
                        color: hues.hues.length > 0 ? Qt.hsla((((hues.hues[0] % 360) + 360) % 360) / 360, 0.72, 0.62, 1) : Tokens.accent
                        border.width: 2 * root.px
                        border.color: Qt.rgba(1, 1, 1, 0.45)
                    }
                    Line {
                        id: kicker
                        objectName: "gameKicker"
                        visible: !root.inSubpage
                        unit: root.px
                        x: root.margin + (consolePlanet.visible ? 28 * root.px : 0)
                        y: 190 * root.px
                        width: 872 * root.px
                        text: Page.kicker
                        boardLine: true
                        capitalization: Font.AllUppercase
                        color: ink.rose
                        elide: Text.ElideRight
                        size: 20
                        weight: Font.DemiBold
                        spacing: 0.22 * 20
                    }
                    // The title's line box, the board's line height of 1.02 (EclipseGame:44): the next line follows it.
                    Item {
                        id: titleLine
                        objectName: "gameTitleLine"
                        visible: !root.inSubpage
                        x: root.margin
                        y: kicker.y + kicker.height + 22 * root.px
                        width: 900 * root.px
                        height: title.lineCount * title.lineHeight * root.px
                    }
                    Line {
                        id: title
                        objectName: "gameTitle"
                        visible: !root.inSubpage
                        unit: root.px
                        x: root.margin
                        // The face's own height about the line box's middle, as CSS spreads a line's leading equally above and below.
                        y: titleLine.y + (titleLine.height - height) / 2
                        width: 900 * root.px
                        text: Page.title
                        color: Tokens.textStrong
                        elide: Text.ElideRight
                        lineHeightMode: Text.FixedHeight
                        lineHeight: 1.02 * 104
                        size: 104
                        weight: Tokens.weightTitle
                        spacing: -0.02 * 104
                    }
                    Line {
                        id: facts
                        objectName: "gameLine"
                        visible: !root.inSubpage
                        unit: root.px
                        x: root.margin
                        y: titleLine.y + titleLine.height + 22 * root.px
                        width: 900 * root.px
                        text: Page.line
                        boardLine: true
                        color: Tokens.muted
                        elide: Text.ElideRight
                        size: 24
                        weight: Tokens.weightSentence
                    }
                    Row {
                        objectName: "gamePills"
                        visible: !root.inSubpage
                        x: root.margin
                        // The column's gap and the buttons' own margin above them (EclipseGame:42, 46).
                        y: facts.y + facts.height + (22 + 10) * root.px
                        spacing: 16 * root.px
                        Repeater {
                            id: pills
                            model: Page.pills
                            delegate: PillSlot {}
                        }
                    }
                    // Upper-right Cover & Facts Card (visible: !root.inSubpage, x: 1148, y: 150, w: 676).
                    GameHeroCard {
                        id: heroCard
                        visible: !root.inSubpage
                        x: 1148 * root.px
                        y: 150 * root.px
                        width: 676 * root.px
                        unit: root.px
                        pixelScale: canvas.unit
                        planetColor: consolePlanet.color
                    }
                    Tabs {
                        visible: !root.inSubpage
                        unit: root.px
                        controller: frame.controller
                        tabs: root.inSubpage ? [] : Page.tabs
                        current: Page.tab
                        currentInk: ink.current
                        x: root.margin
                        y: 656 * root.px
                        onChosen: (index) => Actions.pageTab(index)
                    }
                    GameTabsBody {
                        id: tabsBody
                        unit: root.px
                        pixelScale: canvas.unit
                        margin: root.margin
                        controller: frame.controller
                        inSubpage: root.inSubpage
                        inPackage: root.inPackage
                        firstPillItem: (pills.itemAt(0) as PillSlot)?.walk ?? null
                        onFocusFirstPill: (reason) => root.focusFirstPill(reason)
                        onFocusTrail: root.focusTrail()
                    }
                    GameSubpages {
                        id: subpages
                        unit: root.px
                        pixelScale: canvas.unit
                        margin: root.margin
                        controller: frame.controller
                        inEdit: root.inEdit
                        inCover: root.inCover
                        inScrape: root.inScrape
                        trailActiveFocus: trail.activeFocus
                        onFocusTrail: root.focusTrail()
                    }
                    GameViewerAndCrop {
                        id: viewerAndCrop
                        unit: root.px
                        pixelScale: canvas.unit
                        margin: root.margin
                        controller: frame.controller
                        inViewer: root.inViewer
                        inCrop: root.inCrop
                        onFocusTrail: root.focusTrail()
                    }
                    HelpLine {
                        id: helpLine
                        unit: root.px
                        controller: frame.controller
                        model: root.helpEntries
                        ink: ink.help
                        // The foot's middle: 40 above the board's foot, its tallest glyph 38 (EclipseGame:86-90).
                        middle: 1141
                        // Right side: shoulders' Section on the main page, or position count on deeper pages.
                        Item {
                            width: root.inSubpage ? (packagePlace.visible ? packagePlace.width : 0) : (sectionsHelp.visible ? sectionsHelp.width : 0)
                            height: root.inSubpage ? (packagePlace.visible ? packagePlace.height : 0) : (sectionsHelp.visible ? sectionsHelp.height : 0)
                            SectionsHelp {
                                id: sectionsHelp
                                visible: !root.inSubpage && Page.boardHelp >= 0
                                unit: root.px
                                controller: frame.controller
                                model: Help.entries(Help.PageSections)
                                color: ink.glass
                                borderColor: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 56 / 255)
                                borderWidth: 1
                                pad: 18
                                tall: 46
                                wordsColor: ink.help
                                placeWords: Page.rowPlace.length > 0 ? Page.rowPlace : (Page.tab === Page.States && tabsBody.cardsActiveFocus && tabsBody.cardsCount > 0 && Page.note.length === 0 ? Words.place(tabsBody.cardsCurrentIndex, tabsBody.cardsCount) : "")
                            }
                            Line {
                                id: packagePlace
                                objectName: "packagePlace"
                                visible: Page.rowPlace.length > 0 && ((root.inPackage && tabsBody.rowsActiveFocus) || (root.inEdit && subpages.editActiveFocus) || (root.inCover && subpages.coverActiveFocus) || (root.inScrape && subpages.scrapeActiveFocus) || (root.inCrop && viewerAndCrop.cropActiveFocus) || root.inViewer)
                                unit: root.px
                                boardLine: true
                                text: Page.rowPlace
                                color: Tokens.muted
                                size: 21
                            }
                        }
                    }
                    // The never-played board draws Start in the shoulders' box rather than Home's capsule (EclipseGameNoState:78).
                    Binding {
                        target: helpLine.bar
                        property: "glyph"
                        value: gameGlyph
                    }
                    Component {
                        id: gameGlyph
                        Glyph {
                            unit: root.px
                            side: helpLine.glyphSide
                            ink: ink.help
                            boxMenu: true
                            keyPairs: true
                        }
                    }
                }
            }
            // A button of the board's: Resume or Start, filled with its pad button's glyph (parts/Pill.qml), else outlined, with the heart for Favourite (parts/WordPill.qml).
            component PillSlot: Item {
                id: slot
                required property int index
                required property string label
                required property int button
                required property bool filled
                required property bool heart
                required property bool on
                required property int act
                required property int row
                readonly property Item walk: slot.filled ? lead : word
                width: slot.walk.width
                height: slot.walk.height
                Component.onCompleted: if (slot.index === 0 && !root.inSubpage && (Page.tab === Page.Overview || (Page.tab === Page.Media && Page.mediaNote.length > 0))) slot.walk.forceActiveFocus()
                Pill {
                    id: lead
                    objectName: "pill." + slot.index
                    visible: slot.filled
                    enabled: slot.filled
                    unit: root.px
                    controller: frame.controller
                    place: slot.index
                    pixelScale: canvas.unit
                    button: slot.button
                    label: slot.label
                    filled: lead.activeFocus
                    glows: true
                    playMark: !lead.activeFocus
                    fill: Tokens.surfaceRaised
                    borderWidth: 1.5 * root.px
                    outline: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 140 / 255)
                    leadGlyph: lead.activeFocus
                    labelWeight: Font.DemiBold
                    glyphSide: 46
                    leadLetterSize: 22
                    labelSize: 26
                    lead: lead.activeFocus ? 14 : 26
                    trail: lead.activeFocus ? 34 : 28
                    gap: lead.activeFocus ? 16 : 12
                    // Resume uses RESUME_ACTION from placed_pills so every tab launches the resume point (R-20261123-35).
                    onActivated: Actions.pageAct(slot.act)
                    onActiveFocusChanged: if (lead.activeFocus) Actions.pageFocus(slot.act, 0)
                    Keys.onLeftPressed: (event) => { (pills.itemAt(slot.index - 1) as PillSlot)?.walk?.forceActiveFocus(Qt.TabFocusReason); event.accepted = true }
                    Keys.onRightPressed: (event) => {
                        const next = (pills.itemAt(slot.index + 1) as PillSlot)?.walk ?? null
                        next?.forceActiveFocus(Qt.TabFocusReason)
                        event.accepted = true
                    }
                    Keys.onUpPressed: (event) => { root.focusTrail(); event.accepted = true }
                    Keys.onDownPressed: (event) => { tabsBody.focusDownFromPill(); event.accepted = true }
                }
                WordPill {
                    id: word
                    objectName: "pill." + slot.index
                    visible: !slot.filled
                    enabled: !slot.filled
                    unit: root.px
                    controller: frame.controller
                    place: slot.index
                    pixelScale: canvas.unit
                    label: slot.label
                    heart: slot.heart
                    on: slot.on
                    outline: ink.pillLine
                    onColour: ink.rose
                    onActivated: Actions.pageAct(slot.act)
                    onActiveFocusChanged: if (word.activeFocus) Actions.pageFocus(slot.act, 0)
                    Keys.onLeftPressed: (event) => { (pills.itemAt(slot.index - 1) as PillSlot)?.walk?.forceActiveFocus(Qt.TabFocusReason); event.accepted = true }
                    Keys.onRightPressed: (event) => {
                        const next = (pills.itemAt(slot.index + 1) as PillSlot)?.walk ?? null
                        next?.forceActiveFocus(Qt.TabFocusReason)
                        event.accepted = true
                    }
                    Keys.onUpPressed: (event) => { root.focusTrail(); event.accepted = true }
                    Keys.onDownPressed: (event) => { tabsBody.focusDownFromPill(); event.accepted = true }
                }
            }
        }
    }
}
