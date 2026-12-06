pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Eclipse Shaders (#20) with 14-console sidebar, preset browser, split preview, and inline parameter controls.
FocusScope {
    id: outer
    required property SettingsModel settings
    required property SessionModel session
    property double hostFeed: 0
    property int padFamily: Kit.Families.Xbox
    property int battery: -1
    property string clockText: ""
    property bool inputs: true
    property real rightStickX: 0
    focus: true
    Timer {
        interval: 0
        repeat: false
        running: outer.visible && outer.settings.shadersShown
        onTriggered: outer.settings.shadersInit(outer.hostFeed, outer.session.pausedFrameRgba())
    }
    Component.onDestruction: outer.settings.shadersRelease()
    onHostFeedChanged: if (outer.hostFeed !== 0 && outer.settings.shadersShown) outer.settings.shadersInit(outer.hostFeed, outer.session.pausedFrameRgba())
    Kit.NormalizedCanvas {
        id: canvas
        objectName: "shadersEclipseCanvas"
        readonly property SettingsModel settings: outer.settings
        readonly property SessionModel session: outer.session
        readonly property int padFamily: outer.padFamily
        readonly property int battery: outer.battery
        readonly property string clockText: outer.clockText
        readonly property bool inputs: outer.inputs
        readonly property real rightStickX: outer.rightStickX
        readonly property var board: outer.settings.shadersMeta
        EclipseListModel {
            id: catsModel
            rows: outer.settings.shadersCategoriesJson
        }
        EclipseListModel {
            id: presetsModel
            rows: outer.settings.shadersPresetsJson
        }
        EclipseListModel {
            id: slidersModel
            rows: outer.settings.shadersSlidersJson
        }
        RowsModel {
            id: helpRows
            rows: outer.settings.shadersHelp
        }
        Timer {
            id: previewDebounce
            objectName: "shadersPreviewTimer"
            interval: 120
            repeat: false
            onTriggered: canvas.settings.commitShaderPreview()
        }
        Connections {
            target: canvas.settings
            function onShadersPreviewDebounce() { previewDebounce.restart() }
        }
        FocusScope {
            id: root
            objectName: "shadersEclipse"
            anchors.fill: parent
            focus: true
            readonly property real boardHeight: 1200
            readonly property real px: canvas.designHeight / root.boardHeight
            readonly property real reach: 48 * root.px
            readonly property real pixelScale: canvas.unit
            readonly property SettingsModel settings: canvas.settings
            component ShaderHelpGlyph: Item {
                id: sg
                property int button: Kit.Pad.Accept
                property int family: canvas.padFamily
                property bool lead: false
                property int pair: -1
                readonly property bool drawsPair: sg.button === Kit.Pad.Left || sg.button === Kit.Pad.PageUp
                readonly property bool isRs: sg.button === Kit.Pad.Random
                readonly property bool pairedShoulders: sg.button === Kit.Pad.PageUp && sg.pair >= 0
                readonly property bool named: sg.isRs ? true : baseGlyph.named
                readonly property string word: sg.isRs ? (root.labels?.rsGlyph ?? "") : baseGlyph.word
                readonly property string letter: sg.isRs ? "" : baseGlyph.letter
                readonly property bool filled: sg.isRs ? false : baseGlyph.filled
                readonly property real wordSize: sg.isRs ? 14 : baseGlyph.wordSize
                readonly property real letterSize: baseGlyph.letterSize
                readonly property real leadLetterSize: baseGlyph.leadLetterSize
                readonly property int leadWeight: baseGlyph.leadWeight
                readonly property real corner: sg.isRs ? 9 * root.px : baseGlyph.corner
                readonly property real inset: sg.isRs ? 10 * root.px : baseGlyph.inset
                implicitWidth: sg.isRs ? rsPill.width : glyphRow.implicitWidth
                implicitHeight: sg.isRs ? rsPill.height : glyphRow.implicitHeight
                width: implicitWidth
                height: implicitHeight
                Rectangle {
                    id: rsPill
                    visible: sg.isRs
                    height: 30 * root.px
                    width: (rsMetrics.advanceWidth + 20) * root.px
                    radius: 9 * root.px
                    color: "transparent"
                    border.width: 2 * root.px
                    border.color: Kit.Tokens.muted
                    TextMetrics {
                        id: rsMetrics
                        font.family: Kit.Tokens.faceText
                        font.pixelSize: 14
                        font.weight: Font.Normal
                        text: root.labels?.rsGlyph ?? ""
                    }
                    Shape {
                        width: rsPill.width / root.px
                        height: rsPill.height / root.px
                        scale: root.px
                        transformOrigin: Item.TopLeft
                        preferredRendererType: Shape.CurveRenderer
                        ShapePath {
                            fillColor: ThemeInk.body
                            strokeColor: "transparent"
                            fillRule: ShapePath.WindingFill
                            PathText {
                                x: (rsPill.width / root.px - rsMetrics.tightBoundingRect.width) / 2 - rsMetrics.tightBoundingRect.x
                                y: (rsPill.height / root.px - rsMetrics.tightBoundingRect.height) / 2
                                font: rsMetrics.font
                                text: rsMetrics.text
                            }
                        }
                    }
                }
                Row {
                    id: glyphRow
                    visible: !sg.isRs
                    spacing: 5 * root.px
                    CardGlyph {
                        id: baseGlyph
                        anchors.verticalCenter: parent.verticalCenter
                        unit: root.px
                        button: sg.button
                        family: sg.family
                        lead: sg.lead
                        pair: sg.button === Kit.Pad.Left ? sg.pair : -1
                        side: 32
                        boxSide: 30
                        boxRadius: 9
                        boxPadding: 10
                        wordSize: 14
                        letterSize: 15
                        leadLetterSize: 16
                        leadWeight: Font.Bold
                        boxMenu: true
                        boxOptions: true
                        ink: ThemeInk.body
                        ring: Kit.Tokens.muted
                        leadFill: Kit.Tokens.accent
                        leadInk: Kit.Tokens.overAccent
                    }
                    CardGlyph {
                        anchors.verticalCenter: parent.verticalCenter
                        visible: sg.pairedShoulders
                        unit: root.px
                        button: sg.pair >= 0 ? sg.pair : Kit.Pad.PageDown
                        family: sg.family
                        lead: false
                        side: 32
                        boxSide: 30
                        boxRadius: 9
                        boxPadding: 10
                        wordSize: 14
                        letterSize: 15
                        ink: ThemeInk.body
                        ring: Kit.Tokens.muted
                    }
                }
            }
            readonly property var model: canvas.board
            readonly property var labels: root.model?.labels ?? null
            readonly property var sources: root.model?.sources ?? null
            readonly property var consoles: root.model?.consoles ?? null
            readonly property var activeConsole: root.model?.activeConsole ?? null
            readonly property var pack: root.model?.pack ?? null
            readonly property var search: root.model?.search ?? null
            readonly property var paramsMeta: root.model?.params ?? null
            readonly property var preview: root.model?.preview ?? null
            readonly property real splitRatio: canvas.settings.shadersSplit
            // The right column reaches the screen's margin at any shape; the preview keeps the board's 830 by 450.
            readonly property real asideX: 994 * root.px
            readonly property real asideWidth: Math.max(830 * root.px, root.width - 96 * root.px - root.asideX)
            readonly property real previewHeight: root.asideWidth * 450 / 830
            readonly property real splitPx: root.splitRatio * root.asideWidth
            readonly property bool hasFiltered: !canvas.settings.shadersComparing && (root.preview?.hasShader === true)
            readonly property bool confirmOpen: canvas.settings.shadersConfirmOpen
            readonly property int focusedPresetIdx: canvas.settings.shadersFocusedPreset
            readonly property int activeConsoleIdx: root.activeConsole?.index ?? 0
            readonly property int packBtnIdx: root.model?.packBtn ?? 0
            readonly property int paramBtnIdx: root.model?.paramBtn ?? 0
            TapHandler {}
            FocusScope {
                id: navScope
                objectName: "shadersNavScope"
                anchors.fill: parent
                focus: canvas.inputs && !root.confirmOpen && !canvas.settings.typing
                Timer {
                    interval: 0
                    repeat: false
                    running: navScope.focus && !navScope.activeFocus && !confirmFrame.controller.sheetOpen && canvas.settings.shadersShown
                    onTriggered: navScope.forceActiveFocus()
                }
                Keys.onUpPressed: (event) => event.accepted = canvas.settings.shadersKeyNav(0)
                Keys.onDownPressed: (event) => event.accepted = canvas.settings.shadersKeyNav(1)
                Keys.onLeftPressed: (event) => event.accepted = canvas.settings.shadersKeyNav(2)
                Keys.onRightPressed: (event) => event.accepted = canvas.settings.shadersKeyNav(3)
                Keys.onReturnPressed: (event) => event.accepted = !event.isAutoRepeat && canvas.settings.shadersKeyNav(4)
                Keys.onEnterPressed: (event) => event.accepted = !event.isAutoRepeat && canvas.settings.shadersKeyNav(4)
                Keys.onEscapePressed: (event) => event.accepted = !event.isAutoRepeat && canvas.settings.shadersKeyNav(5)
                Keys.onPressed: (event) => {
                    if (event.key === Qt.Key_X && !event.isAutoRepeat) {
                        canvas.settings.shadersHoldCompare(true)
                        event.accepted = true
                    } else if (event.key === Qt.Key_Y && !event.isAutoRepeat) {
                        event.accepted = canvas.settings.shadersKeyNav(6)
                    } else if (event.key === Qt.Key_PageUp) {
                        event.accepted = canvas.settings.shadersKeyNav(7)
                    } else if (event.key === Qt.Key_PageDown) {
                        event.accepted = canvas.settings.shadersKeyNav(8)
                    } else if (event.key === Qt.Key_BracketLeft && !event.isAutoRepeat) {
                        event.accepted = canvas.settings.shadersKeyNav(10)
                    } else if (event.key === Qt.Key_BracketRight && !event.isAutoRepeat) {
                        event.accepted = canvas.settings.shadersKeyNav(11)
                    }
                }
                Keys.onReleased: (event) => {
                    if (event.key === Qt.Key_X && !event.isAutoRepeat) {
                        canvas.settings.shadersHoldCompare(false)
                        event.accepted = true
                    }
                }
                Connections {
                    target: Kit.PadRouter
                    enabled: navScope.activeFocus
                    function onPressed(button, repeat, jump) { canvas.settings.shadersPadButton(button, true, repeat) }
                    function onReleased(button) { canvas.settings.shadersPadButton(button, false, false) }
                }
                Timer {
                    interval: 8
                    repeat: true
                    running: navScope.activeFocus && Kit.PadRouter.clockRunning && Kit.PadRouter.pending
                    onTriggered: Kit.PadRouter.pump()
                }
                Timer {
                    id: splitScrubTimer
                    objectName: "shadersSplitScrubTimer"
                    interval: 16
                    repeat: true
                    running: navScope.activeFocus && Math.abs(canvas.rightStickX) > 0.01
                    onTriggered: canvas.settings.shadersScrubSplit(canvas.rightStickX * 0.018)
                }
            }
            Kit.Backdrop {
                objectName: "shadersBackdrop"
                anchors.fill: parent
                ground: Kit.Tokens.surface
                pixelScale: canvas.unit
            }
            EclipseLimbBackdrop {
                objectName: "shadersLimbBackdrop"
                anchors.fill: parent
                unit: root.px
                pixelScale: canvas.unit
                opacity: ThemeInk.isLight ? 0.55 : 0.72
            }
            // Top header bar (left 96, top 40, height 64).
            Item {
                id: headerBar
                objectName: "shadersHeader"
                x: 96 * root.px
                y: 40 * root.px
                width: root.width - 192 * root.px
                height: 64 * root.px
                Shape {
                    id: crescent
                    objectName: "shadersMark"
                    x: 0
                    y: 15 * root.px
                    readonly property real box: 34
                    width: crescent.box
                    height: crescent.box
                    scale: (34 * root.px) / crescent.box
                    transformOrigin: Item.TopLeft
                    preferredRendererType: Shape.CurveRenderer
                    ShapePath {
                        fillColor: Kit.Tokens.coronaColor
                        strokeColor: "transparent"
                        fillRule: ShapePath.OddEvenFill
                        PathSvg { path: Marks.menuCrescent }
                    }
                }
                Item {
                    id: crumbsRow
                    objectName: "shadersCrumbs"
                    x: (34 + 28) * root.px
                    y: 0
                    width: crumbScreenFilter.x + crumbScreenFilter.width
                    height: headerBar.height
                    CardLine {
                        id: crumbSettings
                        objectName: "crumbSettings"
                        x: 0
                        y: (headerBar.height - crumbSettings.height) / 2
                        unit: root.px
                        boardLine: true
                        size: 24
                        weight: Font.Normal
                        color: Kit.Tokens.muted
                        text: root.labels?.settings ?? ""
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: canvas.settings.shadersBack()
                        }
                    }
                    CardLine {
                        id: crumbSlash0
                        objectName: "crumbSlash.0"
                        x: crumbSettings.x + crumbSettings.width + 14 * root.px
                        y: (headerBar.height - crumbSlash0.height) / 2
                        unit: root.px
                        boardLine: true
                        size: 24
                        weight: Font.Normal
                        color: ThemeInk.dim
                        text: root.labels?.slash ?? ""
                    }
                    CardLine {
                        id: crumbPicture
                        objectName: "crumbPicture"
                        visible: (root.labels?.picture ?? "").length > 0
                        x: crumbSlash0.x + crumbSlash0.width + 14 * root.px
                        y: (headerBar.height - crumbPicture.height) / 2
                        unit: root.px
                        boardLine: true
                        size: 24
                        weight: Font.Normal
                        color: Kit.Tokens.muted
                        text: root.labels?.picture ?? ""
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: canvas.settings.shadersBack()
                        }
                    }
                    CardLine {
                        id: crumbSlash1
                        objectName: "crumbSlash.1"
                        visible: (root.labels?.picture ?? "").length > 0
                        x: crumbPicture.x + crumbPicture.width + 14 * root.px
                        y: (headerBar.height - crumbSlash1.height) / 2
                        unit: root.px
                        boardLine: true
                        size: 24
                        weight: Font.Normal
                        color: ThemeInk.dim
                        text: root.labels?.slash ?? ""
                    }
                    CardLine {
                        id: crumbScreenFilter
                        objectName: "crumbScreenFilter"
                        x: ((root.labels?.picture ?? "").length > 0 ? crumbSlash1.x + crumbSlash1.width : crumbSlash0.x + crumbSlash0.width) + 14 * root.px
                        y: (headerBar.height - crumbScreenFilter.height) / 2
                        unit: root.px
                        boardLine: true
                        size: 24
                        weight: Font.DemiBold
                        color: Kit.Tokens.text
                        text: root.labels?.filter ?? ""
                    }
                }
                Item {
                    objectName: "shadersStatus"
                    anchors.fill: parent
                    // Bulk apply & reset controls aligned over the preview column.
                    Row {
                        objectName: "shaderBulkActions"
                        x: 898 * root.px
                        y: (headerBar.height - height) / 2
                        spacing: 8 * root.px
                        Rectangle {
                            objectName: "applyAllTvButton"
                            width: applyTvTxt.width + 22 * root.px
                            height: 36 * root.px
                            radius: 18 * root.px
                            color: Kit.Tokens.surfaceRaised
                            border.width: 1 * root.px
                            border.color: ThemeInk.pillBorder
                            CardLine {
                                id: applyTvTxt
                                anchors.centerIn: parent
                                unit: root.px
                                boardLine: true
                                size: 13
                                weight: Font.DemiBold
                                color: Kit.Tokens.text
                                text: root.labels?.applyAllTv ?? ""
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    canvas.settings.shadersCategory(1001)
                                    canvas.settings.shadersKeyNav(4)
                                }
                            }
                        }
                        Rectangle {
                            objectName: "applyAllHandheldButton"
                            width: applyHhTxt.width + 22 * root.px
                            height: 36 * root.px
                            radius: 18 * root.px
                            color: Kit.Tokens.surfaceRaised
                            border.width: 1 * root.px
                            border.color: ThemeInk.pillBorder
                            CardLine {
                                id: applyHhTxt
                                anchors.centerIn: parent
                                unit: root.px
                                boardLine: true
                                size: 13
                                weight: Font.DemiBold
                                color: Kit.Tokens.text
                                text: root.labels?.applyAllHandheld ?? ""
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    canvas.settings.shadersCategory(1002)
                                    canvas.settings.shadersKeyNav(4)
                                }
                            }
                        }
                        Rectangle {
                            objectName: "resetConsoleShaderButton"
                            visible: root.activeConsole?.overridden === true
                            width: resetConTxt.width + 20 * root.px
                            height: 36 * root.px
                            radius: 18 * root.px
                            color: ThemeInk.attentionFill
                            border.width: 1 * root.px
                            border.color: ThemeInk.attention
                            CardLine {
                                id: resetConTxt
                                anchors.centerIn: parent
                                unit: root.px
                                boardLine: true
                                size: 13
                                weight: Font.DemiBold
                                color: ThemeInk.attention
                                text: root.labels?.resetConsoleDefault ?? ""
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: {
                                    canvas.settings.shadersCategory(1003)
                                    canvas.settings.shadersKeyNav(4)
                                }
                            }
                        }
                    }
                    CardLine {
                        id: battLine
                        objectName: "battery"
                        visible: canvas.battery >= 0
                        x: clkLine.x - battLine.width - 22 * root.px
                        y: (headerBar.height - battLine.height) / 2
                        unit: root.px
                        boardLine: true
                        size: 22
                        weight: Font.Normal
                        color: Kit.Tokens.text
                        text: canvas.battery >= 0 ? Words.percent(canvas.battery) : ""
                    }
                    CardLine {
                        id: clkLine
                        objectName: "clock"
                        x: headerBar.width - clkLine.width
                        y: (headerBar.height - clkLine.height) / 2
                        unit: root.px
                        boardLine: true
                        size: 22
                        weight: Font.DemiBold
                        color: Kit.Tokens.text
                        text: canvas.clockText
                    }
                }
            }

            ShadersSidebar {
                anchors.fill: parent
                host: root
            }

            ShadersCatalogColumn {
                anchors.fill: parent
                host: root
                catsModel: catsModel
                presetsModel: presetsModel
            }

            ShadersPreviewStage {
                anchors.fill: parent
                host: root
            }

            ShadersParamsPane {
                anchors.fill: parent
                host: root
                slidersModel: slidersModel
            }

            // Footer help bar (left 96, bottom 34, middle 1147).
            Kit.HelpBar {
                id: helpBar
                objectName: "help"
                x: 96 * root.px
                y: root.height - 53 * root.px - helpBar.height / 2
                model: helpRows
                family: canvas.padFamily
                fitted: true
                ruled: false
                color: "transparent"
                labelColor: ThemeInk.body
                iconColor: Kit.Tokens.muted
                leadStyle: Kit.GlyphStyles.Filled
                leadColor: Kit.Tokens.accent
                entrySpacing: 22 * root.px
                glyphGap: 9 * root.px
                glyphSize: 32 * root.px
                snapped: false
                onPressed: (button) => canvas.settings.shadersPadButton(button, true, false)
                label: Component {
                    CardLine {
                        id: helpWordLine
                        objectName: "helpWords-" + helpWordLine.text
                        unit: root.px
                        boardLine: true
                        size: 19
                    }
                }
                glyph: Component {
                    ShaderHelpGlyph {}
                }
            }
            Rectangle {
                objectName: "shadersCounterPill"
                visible: counterWords.text.length > 0
                x: root.width - 96 * root.px - width
                y: root.height - 53 * root.px - height / 2
                width: counterWords.width + 32 * root.px
                height: 36 * root.px
                radius: 18 * root.px
                color: ThemeInk.glassPill
                border.width: 1 * root.px
                border.color: ThemeInk.hairline
                CardLine {
                    id: counterWords
                    objectName: "shadersCounter"
                    anchors.centerIn: parent
                    unit: root.px
                    boardLine: true
                    size: 16
                    weight: Font.Normal
                    family: Kit.Tokens.faceCode
                    color: Kit.Tokens.muted
                    text: canvas.settings.shadersCounter
                }
            }
            // Pack removal confirm (#14) over the board.
            Kit.Frame {
                id: confirmFrame
                anchors.fill: parent
                form: Kit.Forms.BigScreen
                surfaceDrawn: false
                helpShown: false
                focus: root.confirmOpen
                controller.navigationShown: false
                QuestionHost {
                    id: removeConfirm
                    objectName: "removeConfirm"
                    controller: confirmFrame.controller
                    title: root.labels?.confirmTitle ?? ""
                    message: root.labels?.confirmMessage ?? ""
                    choices: root.labels?.confirmChoices ?? null
                    backIndex: 0
                    padFamily: canvas.padFamily
                    titleFont: Qt.font({ family: Kit.Tokens.faceLabel, pixelSize: Kit.Tokens.fontTitle, weight: Kit.Tokens.weightTitle })
                    bodyFont: Qt.font({ family: Kit.Tokens.faceText, pixelSize: Kit.Tokens.fontBody })
                    captionFont: Qt.font({ family: Kit.Tokens.faceText, pixelSize: Kit.Tokens.fontCaption })
                    rowFont: Qt.font({ family: Kit.Tokens.faceText, pixelSize: Kit.Tokens.fontRow })
                    helpFont: Qt.font({ family: Kit.Tokens.faceText, pixelSize: 20 })
                    help: HelpModel { screen: HelpModel.QuestionBack }
                    showing: root.confirmOpen
                    onChosen: (index) => canvas.settings.shadersConfirmRemove(index === 1)
                }
            }
        }
    }
}
