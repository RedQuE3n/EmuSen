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

    readonly property bool eclipseMode: Kit.Tokens.coronaRim > 0
    readonly property real boardHeight: 1200
    readonly property real px: Kit.CanvasUnits.designHeight / tab.boardHeight
    readonly property var wb: tab.themes.workbench ?? ({})
    readonly property var words: tab.wb.words ?? ({})
    readonly property var sel: tab.wb.selected ?? null
    readonly property real stageWidth: tab.width - 192 * tab.px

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

        Keys.onEscapePressed: tab.backed()
        Keys.onPressed: (event) => event.accepted = tab.themes.handleWorkbenchKey(event.key)

        Connections {
            target: Kit.PadRouter
            enabled: eclipseWorkbench.activeFocus && tab.eclipseMode
            function onPressed(button, repeat, jump) { tab.themes.handleWorkbenchPad(button, repeat) }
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
            y: 44 * tab.px
            width: tab.stageWidth
            height: 60 * tab.px

            Row {
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                spacing: 14 * tab.px

                Item {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 34 * tab.px
                    height: 34 * tab.px
                    Shape {
                        width: 34
                        height: 34
                        scale: tab.px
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
                    size: 22
                    color: Kit.Tokens.muted
                    TapHandler { onTapped: tab.backed() }
                }

                CardLine {
                    anchors.verticalCenter: parent.verticalCenter
                    unit: tab.px
                    boardLine: true
                    text: tab.words.crumbSep ?? ""
                    size: 22
                    color: ThemeInk.dim
                }

                CardLine {
                    anchors.verticalCenter: parent.verticalCenter
                    unit: tab.px
                    boardLine: true
                    text: tab.words.crumbTools ?? ""
                    size: 22
                    color: Kit.Tokens.muted
                    TapHandler { onTapped: tab.backed() }
                }

                CardLine {
                    anchors.verticalCenter: parent.verticalCenter
                    unit: tab.px
                    boardLine: true
                    text: tab.words.crumbSep ?? ""
                    size: 22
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

        // Mode subtabs (Installed / Catalog [Planned]) + Check All Clean action bar.
        Item {
            id: modeBar
            objectName: "themesModeBar"
            x: 96 * tab.px
            y: 118 * tab.px
            width: tab.stageWidth
            height: 48 * tab.px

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
                    width: catRow.implicitWidth + 30 * tab.px
                    height: 42 * tab.px
                    radius: 21 * tab.px
                    color: tab.wb.isCatalogMode === true ? Kit.Tokens.accent : ThemeInk.glassPill
                    border.width: 1 * tab.px
                    border.color: tab.wb.isCatalogMode === true ? Kit.Tokens.accent : ThemeInk.hairline
                    Row {
                        id: catRow
                        anchors.centerIn: parent
                        spacing: 8 * tab.px
                        CardLine {
                            anchors.verticalCenter: parent.verticalCenter
                            unit: tab.px
                            boardLine: true
                            text: tab.wb.catalogTabLabel ?? ""
                            size: 16
                            weight: Font.Bold
                            color: tab.wb.isCatalogMode === true ? Kit.Tokens.overAccent : Kit.Tokens.text
                        }
                        Rectangle {
                            anchors.verticalCenter: parent.verticalCenter
                            width: catPlanTxt.width + 14 * tab.px
                            height: 22 * tab.px
                            radius: 11 * tab.px
                            color: ThemeInk.attentionFill
                            border.width: 1 * tab.px
                            border.color: ThemeInk.attention
                            CardLine {
                                id: catPlanTxt
                                anchors.centerIn: parent
                                unit: tab.px
                                boardLine: true
                                text: tab.words.plannedBadge ?? ""
                                size: 11
                                weight: Font.Bold
                                color: ThemeInk.attention
                            }
                        }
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
                        size: 15
                        weight: Font.DemiBold
                        color: Kit.Tokens.text
                    }
                    TapHandler { onTapped: tab.themes.verifyAll() }
                }
            }
        }

        // 3-Column Themes Workbench Body.
        RowLayout {
            id: wbBody
            x: 96 * tab.px
            y: 182 * tab.px
            width: tab.stageWidth
            height: tab.height - 278 * tab.px
            spacing: 20 * tab.px

            // Column 1: Format, Compatibility, Licence Filters + Startup Splash Pool.
            Rectangle {
                objectName: "themesFilterPane"
                Layout.preferredWidth: 280 * tab.px
                Layout.fillHeight: true
                radius: 22 * tab.px
                color: ThemeInk.glassStrong
                border.width: 1 * tab.px
                border.color: ThemeInk.hairline

                Flickable {
                    anchors.fill: parent
                    anchors.margins: 18 * tab.px
                    contentWidth: width
                    contentHeight: filterCol.implicitHeight
                    clip: true

                    ColumnLayout {
                        id: filterCol
                        width: parent.width
                        spacing: 8 * tab.px

                        CardLine {
                            unit: tab.px
                            boardLine: true
                            text: tab.words.formatHeading ?? ""
                            size: 12
                            weight: Font.Bold
                            spacing: 1.2
                            color: Kit.Tokens.muted
                        }

                        Repeater {
                            model: tab.wb.formatChips ?? []
                            Rectangle {
                                id: fmtChip
                                required property var modelData
                                readonly property bool active: fmtChip.modelData.active === true
                                objectName: "themesFormatChip." + fmtChip.modelData.key
                                Layout.fillWidth: true
                                Layout.preferredHeight: 36 * tab.px
                                radius: 10 * tab.px
                                color: fmtChip.active ? Kit.Tokens.accent : "transparent"
                                CardLine {
                                    x: 12 * tab.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    unit: tab.px
                                    boardLine: true
                                    text: fmtChip.modelData.label ?? ""
                                    size: 15
                                    weight: fmtChip.active ? Font.Bold : Font.Normal
                                    color: fmtChip.active ? Kit.Tokens.overAccent : Kit.Tokens.text
                                }
                                TapHandler { onTapped: tab.themes.setFormatFilter(fmtChip.modelData.key) }
                            }
                        }

                        Item { Layout.preferredHeight: 8 * tab.px }

                        CardLine {
                            unit: tab.px
                            boardLine: true
                            text: tab.words.compatHeading ?? ""
                            size: 12
                            weight: Font.Bold
                            spacing: 1.2
                            color: Kit.Tokens.muted
                        }

                        Repeater {
                            model: tab.wb.compatChips ?? []
                            Rectangle {
                                id: cmpChip
                                required property var modelData
                                readonly property bool active: cmpChip.modelData.active === true
                                objectName: "themesCompatChip." + cmpChip.modelData.key
                                Layout.fillWidth: true
                                Layout.preferredHeight: 36 * tab.px
                                radius: 10 * tab.px
                                color: cmpChip.active ? Kit.Tokens.accent : "transparent"
                                CardLine {
                                    x: 12 * tab.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    unit: tab.px
                                    boardLine: true
                                    text: cmpChip.modelData.label ?? ""
                                    size: 14
                                    weight: cmpChip.active ? Font.Bold : Font.Normal
                                    color: cmpChip.active ? Kit.Tokens.overAccent : Kit.Tokens.text
                                }
                                TapHandler { onTapped: tab.themes.setCompatFilter(cmpChip.modelData.key) }
                            }
                        }

                        Item { Layout.preferredHeight: 8 * tab.px }

                        CardLine {
                            unit: tab.px
                            boardLine: true
                            text: tab.words.licenceHeading ?? ""
                            size: 12
                            weight: Font.Bold
                            spacing: 1.2
                            color: Kit.Tokens.muted
                        }

                        Repeater {
                            model: tab.wb.licenceChips ?? []
                            Rectangle {
                                id: licChip
                                required property var modelData
                                readonly property bool active: licChip.modelData.active === true
                                objectName: "themesLicenceChip." + licChip.modelData.key
                                Layout.fillWidth: true
                                Layout.preferredHeight: 36 * tab.px
                                radius: 10 * tab.px
                                color: licChip.active ? Kit.Tokens.accent : "transparent"
                                CardLine {
                                    x: 12 * tab.px
                                    anchors.verticalCenter: parent.verticalCenter
                                    unit: tab.px
                                    boardLine: true
                                    text: licChip.modelData.label ?? ""
                                    size: 14
                                    weight: licChip.active ? Font.Bold : Font.Normal
                                    color: licChip.active ? Kit.Tokens.overAccent : Kit.Tokens.text
                                }
                                TapHandler { onTapped: tab.themes.setLicenceFilter(licChip.modelData.key) }
                            }
                        }

                        Item { Layout.preferredHeight: 12 * tab.px }

                        RowLayout {
                            Layout.fillWidth: true
                            CardLine {
                                unit: tab.px
                                boardLine: true
                                text: tab.words.splashHeading ?? ""
                                size: 12
                                weight: Font.Bold
                                spacing: 1.1
                                color: Kit.Tokens.muted
                            }
                            Rectangle {
                                Layout.preferredWidth: spPlanTxt.width + 12 * tab.px
                                Layout.preferredHeight: 20 * tab.px
                                radius: 10 * tab.px
                                color: ThemeInk.attentionFill
                                border.width: 1 * tab.px
                                border.color: ThemeInk.attention
                                CardLine {
                                    id: spPlanTxt
                                    anchors.centerIn: parent
                                    unit: tab.px
                                    boardLine: true
                                    text: tab.words.plannedBadge ?? ""
                                    size: 10
                                    weight: Font.Bold
                                    color: ThemeInk.attention
                                }
                            }
                        }

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 8 * tab.px
                            Repeater {
                                model: tab.wb.splashChips ?? []
                                Rectangle {
                                    id: spBtn
                                    required property var modelData
                                    readonly property bool active: spBtn.modelData.active === true
                                    objectName: "themesSplashPool." + spBtn.modelData.key
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 38 * tab.px
                                    radius: 19 * tab.px
                                    color: spBtn.active ? Kit.Tokens.accent : ThemeInk.glassPill
                                    border.width: 1 * tab.px
                                    border.color: spBtn.active ? Kit.Tokens.accent : ThemeInk.hairline
                                    CardLine {
                                        anchors.centerIn: parent
                                        unit: tab.px
                                        boardLine: true
                                        text: spBtn.modelData.label ?? ""
                                        size: 14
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

            // Column 2: 2-Column Theme Card Grid.
            Rectangle {
                objectName: "themesGridPane"
                Layout.fillWidth: true
                Layout.fillHeight: true
                radius: 22 * tab.px
                color: ThemeInk.glassStrong
                border.width: 1 * tab.px
                border.color: ThemeInk.hairline

                GridView {
                    id: themeCardsGrid
                    objectName: "themesCardGrid"
                    anchors.fill: parent
                    anchors.margins: 18 * tab.px
                    cellWidth: Math.floor(width / 2)
                    cellHeight: 236 * tab.px
                    clip: true
                    model: tab.wb.cards ?? []
                    delegate: Item {
                        id: tCard
                        required property int index
                        required property var modelData
                        readonly property bool isSel: tCard.modelData.selected === true
                        readonly property bool inUse: tCard.modelData.current === true
                        objectName: tCard.modelData.objectName ?? ""
                        width: themeCardsGrid.cellWidth - 12 * tab.px
                        height: themeCardsGrid.cellHeight - 12 * tab.px

                        Rectangle {
                            anchors.fill: parent
                            radius: 18 * tab.px
                            color: tCard.isSel ? Kit.Tokens.surfaceRaised : Kit.Tokens.inputSurface
                            border.width: (tCard.isSel ? 2 : 1) * tab.px
                            border.color: tCard.isSel ? Kit.Tokens.coronaColor : ThemeInk.hairline

                            ColumnLayout {
                                anchors.fill: parent
                                anchors.margins: 12 * tab.px
                                spacing: 8 * tab.px

                                // Card thumbnail mockup or real preview image.
                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    radius: 12 * tab.px
                                    color: Kit.Tokens.surface
                                    border.width: 1 * tab.px
                                    border.color: ThemeInk.hairline
                                    clip: true

                                    Image {
                                        anchors.fill: parent
                                        visible: (tCard.modelData.preview ?? "").length > 0
                                        source: tCard.modelData.preview ?? ""
                                        fillMode: Image.PreserveAspectCrop
                                        asynchronous: false
                                    }

                                    Item {
                                        anchors.fill: parent
                                        visible: (tCard.modelData.preview ?? "").length === 0
                                        Rectangle {
                                            x: 16 * tab.px
                                            y: 22 * tab.px
                                            width: 96 * tab.px
                                            height: 12 * tab.px
                                            radius: 6 * tab.px
                                            color: Kit.Tokens.text
                                        }
                                        Rectangle {
                                            x: 16 * tab.px
                                            y: 44 * tab.px
                                            width: 140 * tab.px
                                            height: 8 * tab.px
                                            radius: 4 * tab.px
                                            color: tCard.modelData.accent ?? Kit.Tokens.coronaColor
                                            opacity: 0.85
                                        }
                                        Row {
                                            x: 16 * tab.px
                                            anchors.bottom: parent.bottom
                                            anchors.bottomMargin: 14 * tab.px
                                            spacing: 8 * tab.px
                                            Repeater {
                                                model: 4
                                                Rectangle {
                                                    required property int index
                                                    width: 44 * tab.px
                                                    height: 44 * tab.px
                                                    radius: 6 * tab.px
                                                    color: ThemeInk.surfaceRaised
                                                    border.width: 1 * tab.px
                                                    border.color: index === 0 ? (tCard.modelData.accent ?? Kit.Tokens.coronaColor) : ThemeInk.hairline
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
                                            text: tCard.modelData.badgeLabel ?? ""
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
                                        text: tCard.modelData.name ?? ""
                                        size: 18
                                        weight: Font.Bold
                                        color: Kit.Tokens.text
                                        elide: Text.ElideRight
                                    }
                                    Rectangle {
                                        Layout.preferredWidth: licBadgeTxt.width + 14 * tab.px
                                        Layout.preferredHeight: 22 * tab.px
                                        radius: 11 * tab.px
                                        color: tCard.modelData.isVerified === true ? ThemeInk.successFill : ThemeInk.attentionFill
                                        border.width: 1 * tab.px
                                        border.color: tCard.modelData.isVerified === true ? ThemeInk.success : ThemeInk.attention
                                        CardLine {
                                            id: licBadgeTxt
                                            anchors.centerIn: parent
                                            unit: tab.px
                                            boardLine: true
                                            text: tCard.modelData.licence ?? ""
                                            size: 10
                                            weight: Font.Bold
                                            color: tCard.modelData.isVerified === true ? ThemeInk.success : ThemeInk.attention
                                        }
                                    }
                                }

                                RowLayout {
                                    Layout.fillWidth: true
                                    CardLine {
                                        Layout.fillWidth: true
                                        unit: tab.px
                                        boardLine: true
                                        text: tCard.modelData.authorLine ?? ""
                                        size: 13
                                        color: Kit.Tokens.muted
                                        elide: Text.ElideRight
                                    }
                                    CardLine {
                                        unit: tab.px
                                        boardLine: true
                                        text: tCard.modelData.variants ?? ""
                                        size: 13
                                        color: ThemeInk.dim
                                    }
                                }
                            }

                            TapHandler {
                                onTapped: tab.themes.selectCard(tCard.modelData.id ?? "")
                            }
                        }
                    }
                }
            }

            // Column 3: Live Preview Switcher, 6 Theme Axes, Verify & Apply Actions.
            Rectangle {
                objectName: "themesInspectorPane"
                Layout.preferredWidth: 500 * tab.px
                Layout.fillHeight: true
                radius: 22 * tab.px
                color: ThemeInk.glassStrong
                border.width: 1 * tab.px
                border.color: ThemeInk.hairline

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 20 * tab.px
                    spacing: 14 * tab.px

                    RowLayout {
                        Layout.fillWidth: true
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2 * tab.px
                            CardLine {
                                objectName: "themesInspectorName"
                                Layout.fillWidth: true
                                unit: tab.px
                                boardLine: true
                                text: tab.sel?.name ?? ""
                                size: 22
                                weight: Font.Bold
                                color: Kit.Tokens.text
                                elide: Text.ElideRight
                            }
                            CardLine {
                                Layout.fillWidth: true
                                unit: tab.px
                                boardLine: true
                                text: tab.sel?.line ?? ""
                                size: 13
                                color: Kit.Tokens.muted
                                elide: Text.ElideRight
                            }
                        }

                        // Home | Gamelist | Splash live preview mode switcher.
                        Row {
                            objectName: "themesPreviewSwitcher"
                            spacing: 6 * tab.px
                            Repeater {
                                model: tab.wb.previewChips ?? []
                                Rectangle {
                                    id: pvModeBtn
                                    required property var modelData
                                    readonly property bool active: pvModeBtn.modelData.active === true
                                    objectName: "themesPreviewMode." + pvModeBtn.modelData.key
                                    width: pvTxt.width + 18 * tab.px
                                    height: 30 * tab.px
                                    radius: 15 * tab.px
                                    color: pvModeBtn.active ? Kit.Tokens.accent : ThemeInk.glassPill
                                    border.width: 1 * tab.px
                                    border.color: pvModeBtn.active ? Kit.Tokens.accent : ThemeInk.hairline
                                    CardLine {
                                        id: pvTxt
                                        anchors.centerIn: parent
                                        unit: tab.px
                                        boardLine: true
                                        text: pvModeBtn.modelData.label ?? ""
                                        size: 12
                                        weight: Font.Bold
                                        color: pvModeBtn.active ? Kit.Tokens.overAccent : Kit.Tokens.text
                                    }
                                    TapHandler { onTapped: tab.themes.setPreviewView(pvModeBtn.modelData.key) }
                                }
                            }
                        }
                    }

                    // Live Preview Stage (Home / Gamelist / Splash).
                    Rectangle {
                        objectName: "themesLivePreview"
                        Layout.fillWidth: true
                        Layout.preferredHeight: 228 * tab.px
                        radius: 16 * tab.px
                        color: Kit.Tokens.surface
                        border.width: 1.5 * tab.px
                        border.color: ThemeInk.coronaSoft
                        clip: true

                        Image {
                            anchors.fill: parent
                            visible: tab.wb.isHomePreview !== false && (tab.sel?.preview ?? "").length > 0
                            source: tab.sel?.preview ?? ""
                            fillMode: Image.PreserveAspectCrop
                            asynchronous: false
                        }

                        Item {
                            anchors.fill: parent
                            visible: tab.wb.isHomePreview !== false && (tab.sel?.preview ?? "").length === 0
                            ColumnLayout {
                                anchors.fill: parent
                                anchors.margins: 18 * tab.px
                                spacing: 10 * tab.px
                                CardLine {
                                    unit: tab.px
                                    boardLine: true
                                    text: tab.sel?.previewHeading ?? ""
                                    size: 13
                                    weight: Font.Bold
                                    color: tab.sel?.accent ?? Kit.Tokens.coronaColor
                                }
                                RowLayout {
                                    Layout.fillWidth: true
                                    Layout.fillHeight: true
                                    spacing: 16 * tab.px
                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 6 * tab.px
                                        CardLine {
                                            unit: tab.px
                                            boardLine: true
                                            text: tab.words.libraryPreview ?? ""
                                            size: 20
                                            weight: Font.Bold
                                            color: Kit.Tokens.text
                                        }
                                        CardLine {
                                            unit: tab.px
                                            boardLine: true
                                            text: tab.sel?.previewSub ?? ""
                                            size: 13
                                            color: Kit.Tokens.muted
                                        }
                                        Rectangle {
                                            Layout.preferredWidth: 112 * tab.px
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
                                        Layout.preferredWidth: 180 * tab.px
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
                                            size: 14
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
                                anchors.margins: 18 * tab.px
                                spacing: 14 * tab.px
                                ColumnLayout {
                                    Layout.preferredWidth: 186 * tab.px
                                    Layout.fillHeight: true
                                    spacing: 6 * tab.px
                                    Repeater {
                                        model: 5
                                        Rectangle {
                                            required property int index
                                            Layout.fillWidth: true
                                            Layout.fillHeight: true
                                            radius: 8 * tab.px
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
                                        size: 14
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
                                spacing: 12 * tab.px
                                Rectangle {
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    width: 84 * tab.px
                                    height: 84 * tab.px
                                    radius: 42 * tab.px
                                    color: Kit.Tokens.surface
                                    border.width: 3 * tab.px
                                    border.color: Kit.Tokens.coronaColor
                                }
                                CardLine {
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    unit: tab.px
                                    boardLine: true
                                    text: tab.wb.splashCaption ?? ""
                                    size: 16
                                    weight: Font.Bold
                                    color: Kit.Tokens.text
                                }
                            }
                        }
                    }

                    CardLine {
                        unit: tab.px
                        boardLine: true
                        text: tab.words.axesHeading ?? ""
                        size: 12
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
                                Layout.fillWidth: true
                                Layout.preferredHeight: 40 * tab.px
                                radius: 10 * tab.px
                                color: ThemeInk.surfaceRaised
                                border.width: 1 * tab.px
                                border.color: axisBox.modelData.editable ? ThemeInk.coronaSoft : ThemeInk.hairline
                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 10 * tab.px
                                    anchors.rightMargin: 10 * tab.px
                                    CardLine {
                                        unit: tab.px
                                        boardLine: true
                                        text: axisBox.modelData.label ?? ""
                                        size: 13
                                        color: ThemeInk.dim
                                    }
                                    Item { Layout.fillWidth: true }
                                    CardLine {
                                        unit: tab.px
                                        boardLine: true
                                        text: axisBox.modelData.displayValue ?? ""
                                        size: 13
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

                    CardLine {
                        objectName: "themesInspectorFindings"
                        Layout.fillWidth: true
                        unit: tab.px
                        boardLine: true
                        text: (tab.wb.notice ?? "").length > 0 ? tab.wb.notice : (tab.sel?.findings ?? "")
                        size: 14
                        color: Kit.Tokens.muted
                        wrapMode: Text.WordWrap
                        maximumLineCount: 3
                        elide: Text.ElideRight
                    }

                    Item { Layout.fillHeight: true }

                    // Bottom Verify Clean + Apply Theme / Download & Install [Planned] CTA row.
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10 * tab.px

                        Rectangle {
                            objectName: "themesVerifyBtn"
                            visible: tab.sel?.installed === true
                            Layout.preferredWidth: 148 * tab.px
                            Layout.preferredHeight: 46 * tab.px
                            radius: 23 * tab.px
                            color: ThemeInk.glassPill
                            border.width: 1 * tab.px
                            border.color: ThemeInk.hairline
                            CardLine {
                                anchors.centerIn: parent
                                unit: tab.px
                                boardLine: true
                                text: tab.words.verifyClean ?? ""
                                size: 15
                                weight: Font.DemiBold
                                color: Kit.Tokens.text
                            }
                            TapHandler {
                                onTapped: if (tab.sel) tab.themes.check(tab.sel.id ?? "")
                            }
                        }

                        Rectangle {
                            objectName: "themesApplyBtn"
                            Layout.fillWidth: true
                            Layout.preferredHeight: 46 * tab.px
                            radius: 23 * tab.px
                            color: Kit.Tokens.accent
                            CardLine {
                                anchors.centerIn: parent
                                unit: tab.px
                                boardLine: true
                                text: tab.sel?.primaryActionLabel ?? ""
                                size: 16
                                weight: Font.Bold
                                color: Kit.Tokens.overAccent
                            }
                            TapHandler {
                                onTapped: {
                                    if (!tab.sel) return
                                    if (tab.sel.installed) tab.themes.use(tab.sel.id ?? "")
                                    else tab.themes.installCatalogTheme(tab.sel.id ?? "")
                                }
                            }
                        }
                    }
                }
            }
        }

        // Bottom footer strip.
        Item {
            x: 96 * tab.px
            y: tab.height - 70 * tab.px
            width: tab.stageWidth
            height: 36 * tab.px

            Row {
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                spacing: 22 * tab.px
                Row {
                    spacing: 8 * tab.px
                    CardGlyph {
                        anchors.verticalCenter: parent.verticalCenter
                        unit: tab.px
                        button: Kit.Pad.Accept
                        family: tab.padFamily
                        lead: true
                        side: 28
                    }
                    CardLine {
                        anchors.verticalCenter: parent.verticalCenter
                        unit: tab.px
                        boardLine: true
                        text: tab.words.selectHint ?? ""
                        size: 16
                        color: ThemeInk.body
                    }
                }
                Row {
                    spacing: 8 * tab.px
                    CardGlyph {
                        anchors.verticalCenter: parent.verticalCenter
                        unit: tab.px
                        button: Kit.Pad.Back
                        family: tab.padFamily
                        lead: false
                        side: 28
                    }
                    CardLine {
                        anchors.verticalCenter: parent.verticalCenter
                        unit: tab.px
                        boardLine: true
                        text: tab.words.backHint ?? ""
                        size: 16
                        color: ThemeInk.body
                    }
                }
            }

            Rectangle {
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
    }
}
