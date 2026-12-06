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

            ThemesFilterPane {
                host: tab
                Layout.preferredWidth: 260 * tab.px
                Layout.fillHeight: true
            }

            ThemesGridPane {
                host: tab
                cardsModel: themeCardsModel
                Layout.fillWidth: true
                Layout.fillHeight: true
            }

            ThemesInspectorPane {
                host: tab
                Layout.preferredWidth: 510 * tab.px
                Layout.fillHeight: true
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
