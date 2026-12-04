pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Themes & ES-DE screen: Eclipse 2.0 3-column workbench when coronaRim > 0, Reference Kit.Frame otherwise.
Kit.NormalizedCanvas {
    id: tab
    required property ThemesModel themes
    property int padFamily
    property bool bigScreen: true
    property bool inputs: true
    signal backed()
    signal acted(string key)
    signal openFolderRequested(string path)

    readonly property bool eclipseMode: Kit.Tokens.coronaRim > 0
    readonly property real boardHeight: 1200
    readonly property real px: Kit.CanvasUnits.designHeight / tab.boardHeight
    readonly property var wb: tab.themes.workbench ?? ({})
    readonly property var words: tab.wb.words ?? ({})
    readonly property var sel: tab.wb.selected ?? null
    readonly property real stageWidth: tab.width - 192 * tab.px

    EclipseListModel {
        id: themeCardsModel
        rows: tab.themes.cardsJson
    }

    onEclipseModeChanged: if (tab.inputs && tab.eclipseMode) eclipseWorkbench.forceActiveFocus()
    Component.onCompleted: if (tab.inputs && tab.eclipseMode) eclipseWorkbench.forceActiveFocus()

    // Reference theme fallback (only active when Eclipse is not loaded).
    Loader {
        id: referenceLoader
        objectName: "themesReferenceLoader"
        anchors.fill: parent
        active: !tab.eclipseMode
        visible: !tab.eclipseMode
        focus: tab.inputs && !tab.eclipseMode
        sourceComponent: Kit.Frame {
            id: frame
            objectName: "themesFrame"
            anchors.fill: parent
            form: tab.bigScreen ? Kit.Forms.BigScreen : Kit.Forms.Desktop
            focus: tab.inputs && !tab.eclipseMode
            padFamily: tab.padFamily
            helpFont: Qt.font({ family: Kit.Tokens.faceText, pixelSize: 20 })
            helpSpacing: 40
            helpGlyphGap: 10
            controller.sections: tab.themes.kinds
            controller.hasDetail: true
            controller.detailBeside: true
            help: HelpModel {
                screen: tab.themes.help
            }
            navigation: ListView {
                objectName: "themeKinds"
                anchors.fill: parent
                orientation: ListView.Horizontal
                spacing: Kit.Tokens.base * 2
                interactive: false
                model: tab.themes.kinds
                delegate: TabButton {
                    id: kind
                    required property string modelData
                    text: kind.modelData
                    font.family: Kit.Tokens.faceLabel
                    font.weight: Kit.Tokens.weightTitle
                    font.pixelSize: Kit.Tokens.fontTitle
                    focusPolicy: Qt.NoFocus
                    checkable: false
                    checked: kind.modelData === frame.controller.selectedSection
                    onClicked: frame.controller.selectedSection = kind.modelData
                }
            }
            Kit.MenuPanel {
                id: rows
                objectName: "themeRows"
                anchors.fill: parent
                controller: frame.controller
                model: tab.themes
                currentIndex: tab.themes.focused
                onActivated: tab.themes.accept()
                onCurrentIndexChanged: tab.themes.focused = rows.currentIndex
                delegate: Kit.MenuRow {
                    id: row
                    required property var model
                    required property int index
                    width: ListView.view.width
                    controller: frame.controller
                    label: row.model.label
                    value: row.model.value
                    steps: row.model.steps
                    labelFont: Qt.font({ family: Kit.Tokens.faceText, pixelSize: Kit.Tokens.fontRow })
                    current: ListView.isCurrentItem
                    focus: ListView.isCurrentItem
                    onActivated: tab.themes.accept()
                    Keys.onLeftPressed: (event) => {
                        event.accepted = row.steps
                        if (row.steps) tab.themes.step(row.index, -1)
                    }
                    Keys.onRightPressed: (event) => {
                        event.accepted = row.steps
                        if (row.steps) tab.themes.step(row.index, 1)
                    }
                    onActiveFocusChanged: tab.themes.focused = row.activeFocus ? row.index : tab.themes.focused
                }
            }
            detail: Column {
                objectName: "themeDetail"
                anchors.fill: parent
                spacing: Kit.Tokens.base * 2
                Rectangle {
                    width: parent.width
                    height: parent.width * 10 / 16
                    radius: Kit.Tokens.tileRadius
                    color: Kit.Tokens.surfaceRaised
                    Kit.RoundPicture {
                        objectName: "themePreview"
                        anchors.fill: parent
                        visible: tab.themes.preview.length > 0
                        source: tab.themes.preview
                        radius: Kit.Tokens.tileRadius
                    }
                }
                Label {
                    objectName: "themeName"
                    width: parent.width
                    text: tab.themes.name
                    elide: Text.ElideRight
                    color: Kit.Tokens.textStrong
                    font.family: Kit.Tokens.faceLabel
                    font.weight: Kit.Tokens.weightTitle
                    font.pixelSize: Kit.Tokens.fontTitle
                }
                Label {
                    objectName: "themeLine"
                    width: parent.width
                    text: tab.themes.line
                    wrapMode: Text.Wrap
                    color: Kit.Tokens.text
                    font.family: Kit.Tokens.faceText
                    font.pixelSize: Kit.Tokens.fontBody
                }
                Label {
                    objectName: "themeFindings"
                    width: parent.width
                    text: tab.themes.findings
                    wrapMode: Text.Wrap
                    maximumLineCount: 8
                    elide: Text.ElideRight
                    color: Kit.Tokens.muted
                    font.family: Kit.Tokens.faceText
                    font.pixelSize: Kit.Tokens.fontCaption
                }
            }
            Binding {
                target: tab.themes
                property: "kind"
                value: frame.controller.selectedSection
            }
            Connections {
                target: frame.controller
                function onActionInvoked(key) { tab.themes.act(key) }
            }
            Connections {
                target: frame.controller
                function onActionInvoked(key) { tab.acted(key) }
            }
            Connections {
                target: frame.controller
                function onBackDeclined() { tab.backed() }
            }
        }
    }

    // Eclipse 2.0 Tool 6: Themes & ES-DE 3-column workbench.
    FocusScope {
        id: eclipseWorkbench
        objectName: "themesEclipseWorkbench"
        anchors.fill: parent
        visible: tab.eclipseMode
        focus: tab.inputs && tab.eclipseMode

        Keys.onPressed: (event) => event.accepted = tab.themes.handleWorkbenchKey(event.key)

        Connections {
            target: Kit.PadRouter
            enabled: eclipseWorkbench.activeFocus && tab.inputs && tab.eclipseMode
            function onPressed(button, repeat, jump) { tab.themes.handleWorkbenchPad(button, repeat) }
        }

        Timer {
            interval: 16
            repeat: true
            running: eclipseWorkbench.activeFocus && tab.inputs && tab.eclipseMode && Kit.PadRouter.clockRunning && Kit.PadRouter.pending
            onTriggered: Kit.PadRouter.pump()
        }

        Connections {
            target: tab.themes
            function onWorkbenchBacked() { tab.backed() }
        }

        Rectangle {
            anchors.fill: parent
            color: Kit.Tokens.surface
        }

        Kit.Backdrop {
            anchors.fill: parent
            pixelScale: tab.unit
        }

        EclipseLimbBackdrop {
            objectName: "themesLimbBackdrop"
            anchors.fill: parent
            unit: tab.px
            pixelScale: tab.unit
            accentOverride: tab.wb.accentTint ?? ThemeInk.corona
        }

        // Top breadcrumb header strip.
        Item {
            id: topHeader
            objectName: "themesEclipseHeader"
            x: 96 * tab.px
            y: 42 * tab.px
            width: tab.stageWidth
            height: 54 * tab.px

            Row {
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                spacing: 14 * tab.px

                Item {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 32 * tab.px
                    height: 32 * tab.px
                    Shape {
                        width: 34
                        height: 34
                        scale: tab.px * (32 / 34)
                        transformOrigin: Item.TopLeft
                        preferredRendererType: Shape.CurveRenderer
                        ShapePath {
                            fillColor: Kit.Tokens.coronaColor
                            strokeColor: "transparent"
                            fillRule: ShapePath.OddEvenFill
                            PathSvg { path: Marks.menuCrescent }
                        }
                    }
                }

                CardLine {
                    anchors.verticalCenter: parent.verticalCenter
                    unit: tab.px
                    boardLine: true
                    text: tab.words.crumbSettings ?? ""
                    size: 21
                    color: Kit.Tokens.muted
                    TapHandler { onTapped: tab.backed() }
                }

                CardLine {
                    anchors.verticalCenter: parent.verticalCenter
                    unit: tab.px
                    boardLine: true
                    text: tab.words.crumbSep ?? ""
                    size: 21
                    color: ThemeInk.dim
                }

                CardLine {
                    anchors.verticalCenter: parent.verticalCenter
                    unit: tab.px
                    boardLine: true
                    text: tab.words.crumbTools ?? ""
                    size: 21
                    color: Kit.Tokens.muted
                    TapHandler { onTapped: tab.backed() }
                }

                CardLine {
                    anchors.verticalCenter: parent.verticalCenter
                    unit: tab.px
                    boardLine: true
                    text: tab.words.crumbSep ?? ""
                    size: 21
                    color: ThemeInk.dim
                }

                CardLine {
                    objectName: "themesWorkbenchTitle"
                    anchors.verticalCenter: parent.verticalCenter
                    unit: tab.px
                    boardLine: true
                    text: tab.words.title ?? ""
                    size: 24
                    weight: Font.Bold
                    color: Kit.Tokens.text
                }
            }
        }

        // Mode subtabs (Installed / Theme Catalog) + Check All Clean / Open Themes Folder pills.
        Item {
            id: modeBar
            objectName: "themesModeBar"
            x: 96 * tab.px
            y: 108 * tab.px
            width: tab.stageWidth
            height: 46 * tab.px

            Row {
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                spacing: 12 * tab.px

                Rectangle {
                    objectName: "themesTabInstalled"
                    width: instTxt.width + 32 * tab.px
                    height: 42 * tab.px
                    radius: 21 * tab.px
                    color: tab.wb.isInstalledMode !== false ? Kit.Tokens.accent : ThemeInk.glassPill
                    border.width: 1 * tab.px
                    border.color: tab.wb.isInstalledMode !== false ? Kit.Tokens.accent : ThemeInk.hairline
                    CardLine {
                        id: instTxt
                        anchors.centerIn: parent
                        unit: tab.px
                        boardLine: true
                        text: tab.wb.installedTabLabel ?? ""
                        size: 16
                        weight: Font.Bold
                        color: tab.wb.isInstalledMode !== false ? Kit.Tokens.overAccent : Kit.Tokens.text
                    }
                    TapHandler { onTapped: tab.themes.setWorkbenchMode(tab.wb.installedModeKey ?? "") }
                }

                Rectangle {
                    objectName: "themesTabCatalog"
                    width: catTxt.width + 32 * tab.px
                    height: 42 * tab.px
                    radius: 21 * tab.px
                    color: tab.wb.isCatalogMode === true ? Kit.Tokens.accent : ThemeInk.glassPill
                    border.width: 1 * tab.px
                    border.color: tab.wb.isCatalogMode === true ? Kit.Tokens.accent : ThemeInk.hairline
                    CardLine {
                        id: catTxt
                        anchors.centerIn: parent
                        unit: tab.px
                        boardLine: true
                        text: tab.wb.catalogTabLabel ?? ""
                        size: 16
                        weight: Font.Bold
                        color: tab.wb.isCatalogMode === true ? Kit.Tokens.overAccent : Kit.Tokens.text
                    }
                    TapHandler { onTapped: tab.themes.setWorkbenchMode(tab.wb.catalogModeKey ?? "") }
                }
            }

            Row {
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                spacing: 10 * tab.px

                Rectangle {
                    objectName: "themesCheckAllBtn"
                    width: checkAllTxt.width + 28 * tab.px
                    height: 40 * tab.px
                    radius: 20 * tab.px
                    color: ThemeInk.glassStrong
                    border.width: 1 * tab.px
                    border.color: ThemeInk.hairline
                    CardLine {
                        id: checkAllTxt
                        anchors.centerIn: parent
                        unit: tab.px
                        boardLine: true
                        text: tab.words.checkAll ?? ""
                        size: 14
                        weight: Font.DemiBold
                        color: Kit.Tokens.text
                    }
                    TapHandler { onTapped: tab.themes.verifyAll() }
                }

                Rectangle {
                    objectName: "themesTopFolderBtn"
                    width: topFolderTxt.width + 28 * tab.px
                    height: 40 * tab.px
                    radius: 20 * tab.px
                    color: ThemeInk.glassStrong
                    border.width: 1 * tab.px
                    border.color: ThemeInk.hairline
                    CardLine {
                        id: topFolderTxt
                        anchors.centerIn: parent
                        unit: tab.px
                        boardLine: true
                        text: tab.words.openFolder ?? ""
                        size: 14
                        weight: Font.DemiBold
                        color: Kit.Tokens.text
                    }
                    TapHandler { onTapped: tab.themes.openThemesFolder() }
                }
            }
        }

        // 3-Column Themes Workbench Body (Pilot .themes-wb: 260u | 2-col Grid | 510u).
        RowLayout {
            id: wbBody
            x: 96 * tab.px
            y: 168 * tab.px
            width: tab.stageWidth
            height: tab.height - 248 * tab.px
            spacing: 18 * tab.px

            // Column 1 (Zone 0): Format, Compatibility, Licence Filters + Startup Splash Pool.
            Rectangle {
                objectName: "themesFilterPane"
                Layout.preferredWidth: 260 * tab.px
                Layout.fillHeight: true
                radius: 20 * tab.px
                color: ThemeInk.glassStrong
                border.width: (tab.wb.focusZone === 0 ? 2 : 1) * tab.px
                border.color: tab.wb.focusZone === 0 ? ThemeInk.coronaSoft : ThemeInk.hairline

                Flickable {
                    id: filterFlick
                    objectName: "themesFilterFlick"
                    anchors.fill: parent
                    anchors.margins: 16 * tab.px
                    contentWidth: width
                    contentHeight: filterCol.implicitHeight
                    clip: true
                    readonly property int filterFocusIdx: tab.wb.focusZone === 0 ? (tab.wb.filterFocus ?? 0) : -1
                    onFilterFocusIdxChanged: {
                        if (filterFocusIdx < 0 || contentHeight <= height) return
                        const target = filterFocusIdx < 3 ? fmtRep.itemAt(filterFocusIdx)
                            : filterFocusIdx < 7 ? cmpRep.itemAt(filterFocusIdx - 3)
                            : filterFocusIdx < 10 ? licRep.itemAt(filterFocusIdx - 7)
                            : splashRow
                        if (!target) return
                        const pad = 8 * tab.px
                        const maxY = Math.max(0, contentHeight - height)
                        if (target.y - pad < contentY) {
                            contentY = Math.max(0, target.y - pad)
                        } else if (target.y + target.height + pad > contentY + height) {
                            contentY = Math.min(maxY, target.y + target.height + pad - height)
                        }
                    }

                    ColumnLayout {
                        id: filterCol
                        width: parent.width
                        spacing: 6 * tab.px

                        CardLine {
                            unit: tab.px
                            boardLine: true
                            text: tab.words.formatHeading ?? ""
                            size: 11
                            weight: Font.Bold
                            spacing: 1.2
                            color: Kit.Tokens.muted
                        }

                        Repeater {
                            id: fmtRep
                            model: tab.wb.formatChips ?? []
                            Rectangle {
                                id: fmtChip
                                required property var modelData
                                readonly property bool active: fmtChip.modelData.active === true
                                readonly property bool focused: fmtChip.modelData.focused === true
                                objectName: "themesFormatChip." + fmtChip.modelData.key
                                Layout.fillWidth: true
                                Layout.preferredHeight: 34 * tab.px
                                radius: 10 * tab.px
                                color: fmtChip.active ? Kit.Tokens.accent : (fmtChip.focused ? ThemeInk.surfaceRaised : "transparent")
                                border.width: (fmtChip.focused ? 2.5 : 1) * tab.px
                                border.color: fmtChip.focused ? Kit.Tokens.coronaColor : "transparent"
                                CardLine {
                                    x: 12 * tab.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: parent.width - 20 * tab.px
                                    unit: tab.px
                                    boardLine: true
                                    text: fmtChip.modelData.label ?? ""
                                    size: 14
                                    weight: fmtChip.active || fmtChip.focused ? Font.Bold : Font.Normal
                                    color: fmtChip.active ? Kit.Tokens.overAccent : Kit.Tokens.text
                                    elide: Text.ElideRight
                                }
                                TapHandler { onTapped: tab.themes.setFormatFilter(fmtChip.modelData.key) }
                            }
                        }

                        Item { Layout.preferredHeight: 6 * tab.px }

                        CardLine {
                            unit: tab.px
                            boardLine: true
                            text: tab.words.compatHeading ?? ""
                            size: 11
                            weight: Font.Bold
                            spacing: 1.2
                            color: Kit.Tokens.muted
                        }

                        Repeater {
                            id: cmpRep
                            model: tab.wb.compatChips ?? []
                            Rectangle {
                                id: cmpChip
                                required property var modelData
                                readonly property bool active: cmpChip.modelData.active === true
                                readonly property bool focused: cmpChip.modelData.focused === true
                                objectName: "themesCompatChip." + cmpChip.modelData.key
                                Layout.fillWidth: true
                                Layout.preferredHeight: 34 * tab.px
                                radius: 10 * tab.px
                                color: cmpChip.active ? Kit.Tokens.accent : (cmpChip.focused ? ThemeInk.surfaceRaised : "transparent")
                                border.width: (cmpChip.focused ? 2.5 : 1) * tab.px
                                border.color: cmpChip.focused ? Kit.Tokens.coronaColor : "transparent"
                                CardLine {
                                    x: 12 * tab.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: parent.width - 20 * tab.px
                                    unit: tab.px
                                    boardLine: true
                                    text: cmpChip.modelData.label ?? ""
                                    size: 13
                                    weight: cmpChip.active || cmpChip.focused ? Font.Bold : Font.Normal
                                    color: cmpChip.active ? Kit.Tokens.overAccent : Kit.Tokens.text
                                    elide: Text.ElideRight
                                }
                                TapHandler { onTapped: tab.themes.setCompatFilter(cmpChip.modelData.key) }
                            }
                        }

                        Item { Layout.preferredHeight: 6 * tab.px }

                        CardLine {
                            unit: tab.px
                            boardLine: true
                            text: tab.words.licenceHeading ?? ""
                            size: 11
                            weight: Font.Bold
                            spacing: 1.2
                            color: Kit.Tokens.muted
                        }

                        Repeater {
                            id: licRep
                            model: tab.wb.licenceChips ?? []
                            Rectangle {
                                id: licChip
                                required property var modelData
                                readonly property bool active: licChip.modelData.active === true
                                readonly property bool focused: licChip.modelData.focused === true
                                objectName: "themesLicenceChip." + licChip.modelData.key
                                Layout.fillWidth: true
                                Layout.preferredHeight: 34 * tab.px
                                radius: 10 * tab.px
                                color: licChip.active ? Kit.Tokens.accent : (licChip.focused ? ThemeInk.surfaceRaised : "transparent")
                                border.width: (licChip.focused ? 2.5 : 1) * tab.px
                                border.color: licChip.focused ? Kit.Tokens.coronaColor : "transparent"
                                CardLine {
                                    x: 12 * tab.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: parent.width - 20 * tab.px
                                    unit: tab.px
                                    boardLine: true
                                    text: licChip.modelData.label ?? ""
                                    size: 12
                                    weight: licChip.active || licChip.focused ? Font.Bold : Font.Normal
                                    color: licChip.active ? Kit.Tokens.overAccent : Kit.Tokens.text
                                    elide: Text.ElideRight
                                }
                                TapHandler { onTapped: tab.themes.setLicenceFilter(licChip.modelData.key) }
                            }
                        }

                        Item { Layout.preferredHeight: 8 * tab.px }

                        CardLine {
                            unit: tab.px
                            boardLine: true
                            text: tab.words.splashHeading ?? ""
                            size: 11
                            weight: Font.Bold
                            spacing: 1.1
                            color: Kit.Tokens.muted
                        }

                        RowLayout {
                            id: splashRow
                            Layout.fillWidth: true
                            spacing: 8 * tab.px
                            Repeater {
                                model: tab.wb.splashChips ?? []
                                Rectangle {
                                    id: spBtn
                                    required property var modelData
                                    readonly property bool active: spBtn.modelData.active === true
                                    readonly property bool focused: spBtn.modelData.focused === true
                                    objectName: "themesSplashPool." + spBtn.modelData.key
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 36 * tab.px
                                    radius: 18 * tab.px
                                    color: spBtn.active ? Kit.Tokens.accent : ThemeInk.glassPill
                                    border.width: (spBtn.focused ? 2.5 : 1) * tab.px
                                    border.color: spBtn.focused ? Kit.Tokens.coronaColor : (spBtn.active ? Kit.Tokens.accent : ThemeInk.hairline)
                                    CardLine {
                                        anchors.centerIn: parent
                                        unit: tab.px
                                        boardLine: true
                                        text: spBtn.modelData.label ?? ""
                                        size: 13
                                        weight: Font.Bold
                                        color: spBtn.active ? Kit.Tokens.overAccent : Kit.Tokens.text
                                    }
                                    TapHandler { onTapped: tab.themes.setSplashPool(spBtn.modelData.key) }
                                }
                            }
                        }
                    }
                }
            }

            // Column 2 (Zone 1): 2-Column Theme Card Grid with auto-scroll.
            Rectangle {
                objectName: "themesGridPane"
                Layout.fillWidth: true
                Layout.fillHeight: true
                radius: 20 * tab.px
                color: ThemeInk.glassStrong
                border.width: (tab.wb.focusZone === 1 ? 2 : 1) * tab.px
                border.color: tab.wb.focusZone === 1 ? ThemeInk.coronaSoft : ThemeInk.hairline

                CardLine {
                    anchors.centerIn: parent
                    visible: themeCardsModel.count === 0
                    unit: tab.px
                    boardLine: true
                    text: tab.words.emptyCatalog ?? ""
                    size: 16
                    color: Kit.Tokens.muted
                }

                GridView {
                    id: themeCardsGrid
                    objectName: "themesCardGrid"
                    anchors.fill: parent
                    anchors.margins: 16 * tab.px
                    cellWidth: Math.floor(width / 2)
                    cellHeight: 232 * tab.px
                    clip: true
                    model: themeCardsModel
                    currentIndex: tab.wb.selectedIndex ?? 0
                    highlightFollowsCurrentItem: true
                    onCurrentIndexChanged: if (currentIndex >= 0 && currentIndex < count) positionViewAtIndex(currentIndex, GridView.Contain)
                    onCountChanged: if (currentIndex >= 0 && currentIndex < count) positionViewAtIndex(currentIndex, GridView.Contain)
                    onHeightChanged: if (currentIndex >= 0 && currentIndex < count) positionViewAtIndex(currentIndex, GridView.Contain)
                    delegate: Item {
                        id: tCard
                        required property int index
                        required property var item
                        readonly property bool isSel: tCard.item?.selected === true
                        readonly property bool isFoc: tCard.item?.focused === true
                        readonly property bool inUse: tCard.item?.current === true
                        objectName: tCard.item?.objectName ?? ""
                        width: themeCardsGrid.cellWidth - 12 * tab.px
                        height: themeCardsGrid.cellHeight - 12 * tab.px

                        Rectangle {
                            anchors.fill: parent
                            radius: 16 * tab.px
                            color: tCard.isSel ? Kit.Tokens.surfaceRaised : Kit.Tokens.inputSurface
                            border.width: (tCard.isFoc ? 3 : tCard.isSel ? 1.5 : 1) * tab.px
                            border.color: tCard.isFoc ? Kit.Tokens.coronaColor : (tCard.isSel ? ThemeInk.coronaSoft : ThemeInk.hairline)

                            ColumnLayout {
                                anchors.fill: parent
                                anchors.margins: 11 * tab.px
                                spacing: 7 * tab.px

                                // Card thumbnail mockup or real cached screenshot.
                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    radius: 11 * tab.px
                                    color: Kit.Tokens.surface
                                    border.width: 1 * tab.px
                                    border.color: ThemeInk.hairline
                                    clip: true

                                    Image {
                                        anchors.fill: parent
                                        visible: (tCard.item?.preview ?? "").length > 0
                                        source: tCard.item?.preview ?? ""
                                        fillMode: Image.PreserveAspectCrop
                                        asynchronous: true
                                        smooth: true
                                    }

                                    Item {
                                        anchors.fill: parent
                                        visible: (tCard.item?.preview ?? "").length === 0
                                        Rectangle {
                                            x: 14 * tab.px
                                            y: 18 * tab.px
                                            width: 92 * tab.px
                                            height: 11 * tab.px
                                            radius: 5.5 * tab.px
                                            color: Kit.Tokens.text
                                        }
                                        Rectangle {
                                            x: 14 * tab.px
                                            y: 38 * tab.px
                                            width: 132 * tab.px
                                            height: 7 * tab.px
                                            radius: 3.5 * tab.px
                                            color: tCard.item?.accent ?? Kit.Tokens.coronaColor
                                            opacity: 0.85
                                        }
                                        Row {
                                            x: 14 * tab.px
                                            anchors.bottom: parent.bottom
                                            anchors.bottomMargin: 12 * tab.px
                                            spacing: 8 * tab.px
                                            Repeater {
                                                model: 4
                                                Rectangle {
                                                    required property int index
                                                    width: 42 * tab.px
                                                    height: 42 * tab.px
                                                    radius: 6 * tab.px
                                                    color: ThemeInk.surfaceRaised
                                                    border.width: 1 * tab.px
                                                    border.color: index === 0 ? (tCard.item?.accent ?? Kit.Tokens.coronaColor) : ThemeInk.hairline
                                                }
                                            }
                                        }
                                    }

                                    Rectangle {
                                        anchors.right: parent.right
                                        anchors.top: parent.top
                                        anchors.margins: 8 * tab.px
                                        width: chipTxt.width + 16 * tab.px
                                        height: 22 * tab.px
                                        radius: 11 * tab.px
                                        color: tCard.inUse ? ThemeInk.successFill : ThemeInk.glassStrong
                                        border.width: 1 * tab.px
                                        border.color: tCard.inUse ? ThemeInk.success : ThemeInk.hairline
                                        CardLine {
                                            id: chipTxt
                                            anchors.centerIn: parent
                                            unit: tab.px
                                            boardLine: true
                                            text: tCard.item?.badgeLabel ?? ""
                                            size: 11
                                            weight: Font.Bold
                                            color: tCard.inUse ? ThemeInk.success : Kit.Tokens.muted
                                        }
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: 8 * tab.px
                                    CardLine {
                                        Layout.fillWidth: true
                                        unit: tab.px
                                        boardLine: true
                                        text: tCard.item?.name ?? ""
                                        size: 17
                                        weight: Font.Bold
                                        color: Kit.Tokens.text
                                        elide: Text.ElideRight
                                    }
                                    Rectangle {
                                        Layout.preferredWidth: licBadgeTxt.width + 14 * tab.px
                                        Layout.preferredHeight: 21 * tab.px
                                        radius: 10.5 * tab.px
                                        color: tCard.item?.isVerified === true ? ThemeInk.successFill : tCard.item?.isExperimental === true ? ThemeInk.errorFill : ThemeInk.attentionFill
                                        border.width: 1 * tab.px
                                        border.color: tCard.item?.isVerified === true ? ThemeInk.success : tCard.item?.isExperimental === true ? ThemeInk.error : ThemeInk.attention
                                        CardLine {
                                            id: licBadgeTxt
                                            anchors.centerIn: parent
                                            unit: tab.px
                                            boardLine: true
                                            text: tCard.item?.licence ?? ""
                                            size: 10
                                            weight: Font.Bold
                                            color: tCard.item?.isVerified === true ? ThemeInk.success : tCard.item?.isExperimental === true ? ThemeInk.error : ThemeInk.attention
                                        }
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    CardLine {
                                        Layout.fillWidth: true
                                        unit: tab.px
                                        boardLine: true
                                        text: tCard.item?.authorLine ?? ""
                                        size: 12.5
                                        color: Kit.Tokens.muted
                                        elide: Text.ElideRight
                                    }
                                    CardLine {
                                        unit: tab.px
                                        boardLine: true
                                        text: tCard.item?.variants ?? ""
                                        size: 12.5
                                        color: ThemeInk.dim
                                        elide: Text.ElideRight
                                        Layout.maximumWidth: 160 * tab.px
                                    }
                                }
                            }

                            TapHandler {
                                onTapped: tab.themes.selectCard(tCard.item?.id ?? "")
                            }
                        }
                    }
                }
            }

            // Column 3 (Zone 2): Live Preview Stage, Mode Chips, 6 Live ES-DE Theme Axes & Action Pills.
            Rectangle {
                objectName: "themesInspectorPane"
                Layout.preferredWidth: 510 * tab.px
                Layout.fillHeight: true
                radius: 20 * tab.px
                color: ThemeInk.glassStrong
                border.width: (tab.wb.focusZone === 2 ? 2 : 1) * tab.px
                border.color: tab.wb.focusZone === 2 ? ThemeInk.coronaSoft : ThemeInk.hairline

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 18 * tab.px
                    spacing: 12 * tab.px

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10 * tab.px
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2 * tab.px
                            CardLine {
                                objectName: "themesInspectorName"
                                Layout.fillWidth: true
                                unit: tab.px
                                boardLine: true
                                text: tab.sel?.name ?? ""
                                size: 21
                                weight: Font.Bold
                                color: Kit.Tokens.text
                                elide: Text.ElideRight
                            }
                            CardLine {
                                Layout.fillWidth: true
                                unit: tab.px
                                boardLine: true
                                text: tab.sel?.line ?? ""
                                size: 12.5
                                color: Kit.Tokens.muted
                                elide: Text.ElideRight
                            }
                        }

                        // Home | Gamelist | Splash live preview mode switcher.
                        Rectangle {
                            objectName: "themesPreviewSwitcher"
                            Layout.preferredWidth: switcherRow.implicitWidth + 8 * tab.px
                            Layout.preferredHeight: 36 * tab.px
                            radius: 18 * tab.px
                            color: "transparent"
                            border.width: (tab.wb.previewModeFocused === true ? 2.5 : 0) * tab.px
                            border.color: Kit.Tokens.coronaColor

                            Row {
                                id: switcherRow
                                anchors.centerIn: parent
                                spacing: 5 * tab.px
                                Repeater {
                                    model: tab.wb.previewChips ?? []
                                    Rectangle {
                                        id: pvModeBtn
                                        required property var modelData
                                        readonly property bool active: pvModeBtn.modelData.active === true
                                        objectName: "themesPreviewMode." + pvModeBtn.modelData.key
                                        width: pvTxt.width + 16 * tab.px
                                        height: 28 * tab.px
                                        radius: 14 * tab.px
                                        color: pvModeBtn.active ? Kit.Tokens.accent : ThemeInk.glassPill
                                        border.width: 1 * tab.px
                                        border.color: pvModeBtn.active ? Kit.Tokens.accent : ThemeInk.hairline
                                        CardLine {
                                            id: pvTxt
                                            anchors.centerIn: parent
                                            unit: tab.px
                                            boardLine: true
                                            text: pvModeBtn.modelData.label ?? ""
                                            size: 11.5
                                            weight: Font.Bold
                                            color: pvModeBtn.active ? Kit.Tokens.overAccent : Kit.Tokens.text
                                        }
                                        TapHandler { onTapped: tab.themes.setPreviewView(pvModeBtn.modelData.key) }
                                    }
                                }
                            }
                        }
                    }

                    // Live Preview Stage (click or A opens Fullscreen Theme Preview Modal).
                    Rectangle {
                        objectName: "themesLivePreview"
                        Layout.fillWidth: true
                        Layout.preferredHeight: 232 * tab.px
                        radius: 15 * tab.px
                        color: Kit.Tokens.surface
                        border.width: (tab.wb.previewStageFocused === true ? 3 : 1.5) * tab.px
                        border.color: tab.wb.previewStageFocused === true ? Kit.Tokens.coronaColor : ThemeInk.coronaSoft
                        clip: true

                        Image {
                            anchors.fill: parent
                            visible: tab.wb.isHomePreview !== false && (tab.sel?.preview ?? "").length > 0
                            source: tab.sel?.preview ?? ""
                            fillMode: Image.PreserveAspectCrop
                            asynchronous: true
                            smooth: true
                        }

                        Item {
                            anchors.fill: parent
                            visible: tab.wb.isHomePreview !== false && (tab.sel?.preview ?? "").length === 0
                            ColumnLayout {
                                anchors.fill: parent
                                anchors.margins: 16 * tab.px
                                spacing: 10 * tab.px
                                CardLine {
                                    unit: tab.px
                                    boardLine: true
                                    text: tab.sel?.previewHeading ?? ""
                                    size: 13
                                    weight: Font.Bold
                                    color: tab.sel?.accent ?? Kit.Tokens.coronaColor
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                                RowLayout {
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    spacing: 14 * tab.px
                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 6 * tab.px
                                        CardLine {
                                            unit: tab.px
                                            boardLine: true
                                            text: tab.words.libraryPreview ?? ""
                                            size: 19
                                            weight: Font.Bold
                                            color: Kit.Tokens.text
                                        }
                                        CardLine {
                                            Layout.fillWidth: true
                                            unit: tab.px
                                            boardLine: true
                                            text: tab.sel?.previewSub ?? ""
                                            size: 12.5
                                            color: Kit.Tokens.muted
                                            elide: Text.ElideRight
                                        }
                                        Rectangle {
                                            Layout.preferredWidth: 108 * tab.px
                                            Layout.preferredHeight: 28 * tab.px
                                            radius: 14 * tab.px
                                            color: Kit.Tokens.accent
                                            CardLine {
                                                anchors.centerIn: parent
                                                unit: tab.px
                                                boardLine: true
                                                text: tab.words.resumePlay ?? ""
                                                size: 12
                                                weight: Font.Bold
                                                color: Kit.Tokens.overAccent
                                            }
                                        }
                                    }
                                    Rectangle {
                                        Layout.preferredWidth: 176 * tab.px
                                        Layout.fillHeight: true
                                        radius: 10 * tab.px
                                        color: ThemeInk.surfaceRaised
                                        border.width: 1 * tab.px
                                        border.color: tab.sel?.accent ?? ThemeInk.hairline
                                        CardLine {
                                            anchors.centerIn: parent
                                            unit: tab.px
                                            boardLine: true
                                            text: tab.words.livePreview ?? ""
                                            size: 13.5
                                            weight: Font.DemiBold
                                            color: Kit.Tokens.text
                                        }
                                    }
                                }
                            }
                        }

                        Item {
                            objectName: "themesPreviewGamelistStage"
                            anchors.fill: parent
                            visible: tab.wb.isGamelistPreview === true
                            RowLayout {
                                anchors.fill: parent
                                anchors.margins: 16 * tab.px
                                spacing: 12 * tab.px
                                ColumnLayout {
                                    Layout.preferredWidth: 176 * tab.px
                                    Layout.fillHeight: true
                                    spacing: 6 * tab.px
                                    Repeater {
                                        model: 5
                                        Rectangle {
                                            required property int index
                                            Layout.fillWidth: true
                                            Layout.fillHeight: true
                                            radius: 7 * tab.px
                                            color: index === 0 ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                                        }
                                    }
                                }
                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    radius: 10 * tab.px
                                    color: ThemeInk.surfaceRaised
                                    border.width: 1 * tab.px
                                    border.color: tab.sel?.accent ?? ThemeInk.hairline
                                    CardLine {
                                        anchors.centerIn: parent
                                        unit: tab.px
                                        boardLine: true
                                        text: tab.sel?.gamelistCaption ?? ""
                                        size: 13.5
                                        color: Kit.Tokens.text
                                    }
                                }
                            }
                        }

                        Item {
                            objectName: "themesPreviewSplashStage"
                            anchors.fill: parent
                            visible: tab.wb.isSplashPreview === true
                            Column {
                                anchors.centerIn: parent
                                spacing: 10 * tab.px
                                Rectangle {
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    width: 78 * tab.px
                                    height: 78 * tab.px
                                    radius: 39 * tab.px
                                    color: Kit.Tokens.surface
                                    border.width: 3 * tab.px
                                    border.color: Kit.Tokens.coronaColor
                                }
                                CardLine {
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    unit: tab.px
                                    boardLine: true
                                    text: tab.wb.splashCaption ?? ""
                                    size: 15
                                    weight: Font.Bold
                                    color: Kit.Tokens.text
                                }
                            }
                        }

                        // Expand hint chip in bottom-right of preview stage.
                        Rectangle {
                            anchors.right: parent.right
                            anchors.bottom: parent.bottom
                            anchors.margins: 10 * tab.px
                            width: expandHintTxt.width + 18 * tab.px
                            height: 24 * tab.px
                            radius: 12 * tab.px
                            color: ThemeInk.glassStrong
                            border.width: 1 * tab.px
                            border.color: ThemeInk.coronaSoft
                            CardLine {
                                id: expandHintTxt
                                anchors.centerIn: parent
                                unit: tab.px
                                boardLine: true
                                text: tab.words.fullPreview ?? ""
                                size: 11
                                weight: Font.Bold
                                color: Kit.Tokens.coronaColor
                            }
                        }

                        TapHandler { onTapped: tab.themes.openPreviewModal() }
                    }

                    CardLine {
                        unit: tab.px
                        boardLine: true
                        text: tab.words.axesHeading ?? ""
                        size: 11.5
                        weight: Font.Bold
                        spacing: 1.2
                        color: Kit.Tokens.muted
                    }

                    GridLayout {
                        Layout.fillWidth: true
                        columns: 2
                        columnSpacing: 8 * tab.px
                        rowSpacing: 8 * tab.px

                        Repeater {
                            model: tab.wb.axes ?? []
                            Rectangle {
                                id: axisBox
                                required property var modelData
                                readonly property bool isFoc: axisBox.modelData.focused === true
                                objectName: "themesAxis." + (axisBox.modelData.index ?? 0)
                                Layout.fillWidth: true
                                Layout.preferredHeight: 40 * tab.px
                                radius: 10 * tab.px
                                color: axisBox.isFoc ? Kit.Tokens.surfaceRaised : ThemeInk.surfaceRaised
                                border.width: (axisBox.isFoc ? 2.5 : 1) * tab.px
                                border.color: axisBox.isFoc ? Kit.Tokens.coronaColor : (axisBox.modelData.editable ? ThemeInk.coronaSoft : ThemeInk.hairline)
                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 10 * tab.px
                                    anchors.rightMargin: 10 * tab.px
                                    spacing: 6 * tab.px
                                    CardLine {
                                        unit: tab.px
                                        boardLine: true
                                        text: axisBox.modelData.label ?? ""
                                        size: 12.5
                                        color: ThemeInk.dim
                                    }
                                    Item { Layout.fillWidth: true }
                                    CardLine {
                                        Layout.maximumWidth: 124 * tab.px
                                        unit: tab.px
                                        boardLine: true
                                        text: axisBox.modelData.displayValue ?? ""
                                        size: 12.5
                                        weight: Font.Bold
                                        color: Kit.Tokens.coronaColor
                                        elide: Text.ElideRight
                                    }
                                }
                                TapHandler {
                                    enabled: axisBox.modelData.editable === true
                                    onTapped: tab.themes.stepAxis(axisBox.modelData.index ?? 0, 1)
                                }
                            }
                        }
                    }

                    // Live download progress bar (when downloading/extracting a catalog theme).
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 6 * tab.px
                        radius: 3 * tab.px
                        color: ThemeInk.track
                        visible: tab.wb.installing === true
                        Rectangle {
                            width: parent.width * Math.max(0.08, Math.min(1.0, (tab.wb.installProgress ?? 0) / 100.0))
                            height: parent.height
                            radius: parent.radius
                            color: Kit.Tokens.accent
                        }
                    }

                    CardLine {
                        objectName: "themesInspectorFindings"
                        Layout.fillWidth: true
                        unit: tab.px
                        boardLine: true
                        text: (tab.wb.notice ?? "").length > 0 ? tab.wb.notice : (tab.sel?.findings ?? "")
                        size: 13
                        color: Kit.Tokens.muted
                        wrapMode: Text.WordWrap
                        maximumLineCount: 3
                        elide: Text.ElideRight
                    }

                    Item { Layout.fillHeight: true }

                    // Inspector secondary action row: Full Preview + Verify Clean.
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10 * tab.px

                        Rectangle {
                            objectName: "themesFullPreviewBtn"
                            Layout.fillWidth: true
                            Layout.preferredHeight: 40 * tab.px
                            radius: 20 * tab.px
                            color: ThemeInk.glassPill
                            border.width: (tab.wb.fullPreviewFocused === true ? 2.5 : 1) * tab.px
                            border.color: tab.wb.fullPreviewFocused === true ? Kit.Tokens.coronaColor : ThemeInk.hairline
                            CardLine {
                                anchors.centerIn: parent
                                unit: tab.px
                                boardLine: true
                                text: tab.words.fullPreview ?? ""
                                size: 14
                                weight: Font.DemiBold
                                color: Kit.Tokens.text
                            }
                            TapHandler { onTapped: tab.themes.openPreviewModal() }
                        }

                        Rectangle {
                            objectName: "themesVerifyBtn"
                            visible: tab.sel?.installed === true
                            Layout.fillWidth: true
                            Layout.preferredHeight: 40 * tab.px
                            radius: 20 * tab.px
                            color: ThemeInk.glassPill
                            border.width: (tab.wb.verifyFocused === true ? 2.5 : 1) * tab.px
                            border.color: tab.wb.verifyFocused === true ? Kit.Tokens.coronaColor : ThemeInk.hairline
                            CardLine {
                                anchors.centerIn: parent
                                unit: tab.px
                                boardLine: true
                                text: tab.words.verifyClean ?? ""
                                size: 14
                                weight: Font.DemiBold
                                color: Kit.Tokens.text
                            }
                            TapHandler {
                                onTapped: if (tab.sel) tab.themes.check(tab.sel.id ?? "")
                            }
                        }
                    }

                    // Inspector primary CTA row: Apply Theme / Download & Install + Open Themes Folder.
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10 * tab.px

                        Rectangle {
                            objectName: "themesApplyBtn"
                            Layout.fillWidth: true
                            Layout.preferredHeight: 46 * tab.px
                            radius: 23 * tab.px
                            color: Kit.Tokens.accent
                            border.width: (tab.wb.primaryFocused === true ? 3 : 0) * tab.px
                            border.color: Kit.Tokens.coronaColor
                            CardLine {
                                anchors.centerIn: parent
                                unit: tab.px
                                boardLine: true
                                text: tab.sel?.primaryActionLabel ?? ""
                                size: 15.5
                                weight: Font.Bold
                                color: Kit.Tokens.overAccent
                            }
                            TapHandler {
                                onTapped: tab.themes.primaryAction()
                            }
                        }

                        Rectangle {
                            objectName: "themesOpenFolderBtn"
                            Layout.preferredWidth: openFldTxt.width + 26 * tab.px
                            Layout.preferredHeight: 46 * tab.px
                            radius: 23 * tab.px
                            color: ThemeInk.glassPill
                            border.width: (tab.wb.openFolderFocused === true ? 2.5 : 1) * tab.px
                            border.color: tab.wb.openFolderFocused === true ? Kit.Tokens.coronaColor : ThemeInk.hairline
                            CardLine {
                                id: openFldTxt
                                anchors.centerIn: parent
                                unit: tab.px
                                boardLine: true
                                text: tab.words.openFolder ?? ""
                                size: 13.5
                                weight: Font.DemiBold
                                color: Kit.Tokens.text
                            }
                            TapHandler { onTapped: tab.themes.openThemesFolder() }
                        }
                    }
                }
            }
        }

        // Dynamic bottom-left EclipseBoardHelpBar + right title pill.
        Item {
            visible: !(tab.wb.modal?.open === true)
            x: 96 * tab.px
            y: tab.height - 64 * tab.px
            width: tab.stageWidth
            height: 40 * tab.px

            EclipseBoardHelpBar {
                objectName: "themesEclipseHelpBar"
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - footPill.width - 24 * tab.px
                height: parent.height
                unit: tab.px
                entriesJson: tab.themes.footerHelp
                padFamily: tab.padFamily
            }

            Rectangle {
                id: footPill
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                width: footTag.width + 26 * tab.px
                height: 32 * tab.px
                radius: 16 * tab.px
                color: ThemeInk.glassPill
                border.width: 1 * tab.px
                border.color: ThemeInk.hairline
                CardLine {
                    id: footTag
                    anchors.centerIn: parent
                    unit: tab.px
                    boardLine: true
                    text: tab.words.title ?? ""
                    size: 14
                    color: Kit.Tokens.muted
                }
            }
        }

        // Full-Screen Theme Preview Modal overlay.
        ThemePreviewModal {
            unit: tab.px
            modal: tab.wb.modal ?? ({})
            words: tab.words
            footerHelp: tab.themes.footerHelp
            padFamily: tab.padFamily
            onCloseRequested: tab.themes.closePreviewModal()
            onStepShot: (delta) => tab.themes.stepPreviewShot(delta)
            onSelectShot: (index) => tab.themes.selectPreviewShot(index)
            onPrimaryRequested: tab.themes.primaryAction()
        }
    }
}
