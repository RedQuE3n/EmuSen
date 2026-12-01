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
            // Left column: 14-console sidebar (x 96, y 130, w 380, h 720).
            Rectangle {
                id: consoleSidebar
                objectName: "consoleSidebar"
                x: 96 * root.px
                y: 130 * root.px
                width: 380 * root.px
                height: packCard.y - consoleSidebar.y - 16 * root.px
                radius: 18 * root.px
                color: Kit.Tokens.inputSurface
                border.width: 1 * root.px
                border.color: ThemeInk.hairline
                Flickable {
                    id: consoleFlick
                    anchors.fill: parent
                    anchors.margins: 12 * root.px
                    contentWidth: width
                    contentHeight: consoleCol.height
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds
                    Column {
                        id: consoleCol
                        width: consoleFlick.width
                        spacing: 4 * root.px
                        CardLine {
                            objectName: "consolesHeader.tv"
                            width: consoleCol.width
                            unit: root.px
                            boardLine: true
                            size: 13
                            weight: Font.DemiBold
                            spacing: 1.56
                            capitalization: Font.AllUppercase
                            color: Kit.Tokens.muted
                            text: root.labels?.tvHeading ?? ""
                        }
                        Repeater {
                            model: root.consoles
                            Item {
                                id: tvItem
                                required property var modelData
                                readonly property bool isFocused: canvas.settings.shadersFocusZone === 1 && root.activeConsoleIdx === tvItem.modelData.index
                                readonly property bool isActive: tvItem.modelData.active === true
                                visible: tvItem.modelData.isTv === true
                                width: consoleCol.width
                                height: visible ? 40 * root.px : 0
                                Rectangle {
                                    objectName: tvItem.visible ? (tvItem.modelData.rowName ?? "") : ""
                                    anchors.fill: parent
                                    radius: 10 * root.px
                                    color: tvItem.isActive ? Kit.Tokens.accent : (tvItem.isFocused ? Kit.Tokens.surfaceRaised : "transparent")
                                    Kit.FocusRing {
                                        objectName: tvItem.visible ? (tvItem.modelData.ringName ?? "") : ""
                                        visible: tvItem.isFocused
                                        anchors.fill: parent
                                        radius: 10 * root.px
                                        gap: 2 * root.px
                                        thickness: 2 * root.px
                                        glowColor: Kit.Tokens.glowColor
                                        glowBlur: 24 * root.px
                                        glowSpread: 5 * root.px
                                        pixelScale: canvas.unit
                                    }
                                    CardLine {
                                        id: tvName
                                        objectName: tvItem.visible ? (tvItem.modelData.nameName ?? "") : ""
                                        x: 12 * root.px
                                        y: (parent.height - tvName.height) / 2
                                        width: 156 * root.px
                                        unit: root.px
                                        boardLine: true
                                        size: 16
                                        weight: tvItem.isActive ? Font.DemiBold : Font.Normal
                                        color: tvItem.isActive ? Kit.Tokens.overAccent : Kit.Tokens.text
                                        elide: Text.ElideRight
                                        text: tvItem.modelData.name ?? ""
                                    }
                                    Rectangle {
                                        visible: tvItem.modelData.overridden === true
                                        x: tvName.x + Math.min(tvName.implicitWidth, tvName.width) + 6 * root.px
                                        y: (parent.height - height) / 2
                                        width: 6 * root.px
                                        height: 6 * root.px
                                        radius: 3 * root.px
                                        color: tvItem.isActive ? Kit.Tokens.overAccent : Kit.Tokens.coronaColor
                                    }
                                    CardLine {
                                        objectName: tvItem.visible ? (tvItem.modelData.shaderName ?? "") : ""
                                        x: parent.width - 12 * root.px - width
                                        y: (parent.height - height) / 2
                                        width: 148 * root.px
                                        unit: root.px
                                        boardLine: true
                                        size: 13
                                        weight: Font.Normal
                                        family: Kit.Tokens.faceCode
                                        horizontalAlignment: Text.AlignRight
                                        color: tvItem.isActive ? Kit.Tokens.overAccent : Kit.Tokens.muted
                                        elide: Text.ElideRight
                                        text: tvItem.modelData.activeShader ?? ""
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: canvas.settings.shadersChooseConsole(tvItem.modelData.index)
                                    }
                                }
                            }
                        }
                        Item { width: 1; height: 6 * root.px }
                        CardLine {
                            objectName: "consolesHeader.handheld"
                            width: consoleCol.width
                            unit: root.px
                            boardLine: true
                            size: 13
                            weight: Font.DemiBold
                            spacing: 1.56
                            capitalization: Font.AllUppercase
                            color: Kit.Tokens.muted
                            text: root.labels?.hhHeading ?? ""
                        }
                        Repeater {
                            model: root.consoles
                            Item {
                                id: hhItem
                                required property var modelData
                                readonly property bool isFocused: canvas.settings.shadersFocusZone === 1 && root.activeConsoleIdx === hhItem.modelData.index
                                readonly property bool isActive: hhItem.modelData.active === true
                                visible: hhItem.modelData.isTv !== true
                                width: consoleCol.width
                                height: visible ? 40 * root.px : 0
                                Rectangle {
                                    objectName: hhItem.visible ? (hhItem.modelData.rowName ?? "") : ""
                                    anchors.fill: parent
                                    radius: 10 * root.px
                                    color: hhItem.isActive ? Kit.Tokens.accent : (hhItem.isFocused ? Kit.Tokens.surfaceRaised : "transparent")
                                    Kit.FocusRing {
                                        objectName: hhItem.visible ? (hhItem.modelData.ringName ?? "") : ""
                                        visible: hhItem.isFocused
                                        anchors.fill: parent
                                        radius: 10 * root.px
                                        gap: 2 * root.px
                                        thickness: 2 * root.px
                                        glowColor: Kit.Tokens.glowColor
                                        glowBlur: 24 * root.px
                                        glowSpread: 5 * root.px
                                        pixelScale: canvas.unit
                                    }
                                    CardLine {
                                        id: hhName
                                        objectName: hhItem.visible ? (hhItem.modelData.nameName ?? "") : ""
                                        x: 12 * root.px
                                        y: (parent.height - hhName.height) / 2
                                        width: 156 * root.px
                                        unit: root.px
                                        boardLine: true
                                        size: 16
                                        weight: hhItem.isActive ? Font.DemiBold : Font.Normal
                                        color: hhItem.isActive ? Kit.Tokens.overAccent : Kit.Tokens.text
                                        elide: Text.ElideRight
                                        text: hhItem.modelData.name ?? ""
                                    }
                                    Rectangle {
                                        visible: hhItem.modelData.overridden === true
                                        x: hhName.x + Math.min(hhName.implicitWidth, hhName.width) + 6 * root.px
                                        y: (parent.height - height) / 2
                                        width: 6 * root.px
                                        height: 6 * root.px
                                        radius: 3 * root.px
                                        color: hhItem.isActive ? Kit.Tokens.overAccent : Kit.Tokens.coronaColor
                                    }
                                    CardLine {
                                        objectName: hhItem.visible ? (hhItem.modelData.shaderName ?? "") : ""
                                        x: parent.width - 12 * root.px - width
                                        y: (parent.height - height) / 2
                                        width: 148 * root.px
                                        unit: root.px
                                        boardLine: true
                                        size: 13
                                        weight: Font.Normal
                                        family: Kit.Tokens.faceCode
                                        horizontalAlignment: Text.AlignRight
                                        color: hhItem.isActive ? Kit.Tokens.overAccent : Kit.Tokens.muted
                                        elide: Text.ElideRight
                                        text: hhItem.modelData.activeShader ?? ""
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: canvas.settings.shadersChooseConsole(hhItem.modelData.index)
                                    }
                                }
                            }
                        }
                    }
                }
            }
            // Left column bottom: local shader pack card (x 96, y 866, w 380).
            Rectangle {
                id: packCard
                objectName: "packCard"
                x: 96 * root.px
                y: 866 * root.px
                width: 380 * root.px
                height: packCol.height + 32 * root.px
                radius: 18 * root.px
                color: Kit.Tokens.inputSurface
                border.width: 1 * root.px
                border.color: ThemeInk.hairline
                readonly property bool isBusy: (root.pack?.downloading === true) || (root.pack?.extracting === true)
                readonly property bool hasError: (root.pack?.errorWords ?? "").length > 0
                Column {
                    id: packCol
                    x: 18 * root.px
                    y: 16 * root.px
                    width: packCard.width - 36 * root.px
                    spacing: 10 * root.px
                    CardLine {
                        objectName: "packTitle"
                        width: parent.width
                        unit: root.px
                        boardLine: true
                        size: 18
                        weight: Font.DemiBold
                        color: Kit.Tokens.text
                        text: root.labels?.packTitle ?? ""
                    }
                    CardLine {
                        objectName: "packStatus"
                        width: parent.width
                        unit: root.px
                        boardLine: true
                        boardLineHeight: 21
                        size: 15
                        weight: Font.Normal
                        color: ThemeInk.body
                        wrapMode: Text.WordWrap
                        text: root.pack?.status ?? ""
                    }
                    Row {
                        spacing: 10 * root.px
                        Rectangle {
                            id: openFolderBtn
                            objectName: "openShadersFolderButton"
                            width: openFolderText.width + 24 * root.px
                            height: 40 * root.px
                            radius: 20 * root.px
                            color: Kit.Tokens.surfaceRaised
                            border.width: 1.5 * root.px
                            border.color: openFolderBtn.isFocused ? Kit.Tokens.accent : ThemeInk.pillBorder
                            readonly property bool isFocused: canvas.settings.shadersFocusZone === 2 && root.packBtnIdx === 0
                            Kit.FocusRing {
                                objectName: "openFolderRing"
                                visible: openFolderBtn.isFocused
                                anchors.fill: parent
                                radius: 20 * root.px
                                gap: 3 * root.px
                                thickness: 2 * root.px
                                glowColor: Kit.Tokens.glowColor
                                glowBlur: 28 * root.px
                                glowSpread: 6 * root.px
                                pixelScale: canvas.unit
                            }
                            CardLine {
                                id: openFolderText
                                objectName: "openShadersFolderLabel"
                                x: 12 * root.px
                                y: (openFolderBtn.height - openFolderText.height) / 2
                                unit: root.px
                                boardLine: true
                                size: 15
                                weight: Font.DemiBold
                                color: Kit.Tokens.text
                                text: root.labels?.openFolder ?? ""
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: canvas.settings.shadersOpenFolder()
                            }
                        }
                        Rectangle {
                            id: removeBtn
                            objectName: "removePackButton"
                            visible: root.pack?.installed === true && !packCard.isBusy
                            width: removeText.width + 24 * root.px
                            height: 40 * root.px
                            radius: 20 * root.px
                            color: "transparent"
                            border.width: 1.5 * root.px
                            border.color: removeBtn.isFocused ? Kit.Tokens.accent : ThemeInk.pillBorder
                            readonly property bool isFocused: canvas.settings.shadersFocusZone === 2 && root.packBtnIdx === 1
                            Kit.FocusRing {
                                objectName: "removePackRing"
                                visible: removeBtn.isFocused
                                anchors.fill: parent
                                radius: 20 * root.px
                                gap: 3 * root.px
                                thickness: 2 * root.px
                                glowColor: Kit.Tokens.glowColor
                                glowBlur: 28 * root.px
                                glowSpread: 6 * root.px
                                pixelScale: canvas.unit
                            }
                            CardLine {
                                id: removeText
                                objectName: "removePackLabel"
                                x: 12 * root.px
                                y: (removeBtn.height - removeText.height) / 2
                                unit: root.px
                                boardLine: true
                                size: 15
                                weight: Font.Normal
                                color: ThemeInk.body
                                text: root.labels?.removePack ?? ""
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: canvas.settings.shadersAskRemove()
                            }
                        }
                    }
                    Row {
                        spacing: 10 * root.px
                        Rectangle {
                            id: packActionBtn
                            objectName: "packActionButton"
                            width: packActionText.width + 24 * root.px
                            height: 36 * root.px
                            radius: 18 * root.px
                            color: packCard.isBusy ? ThemeInk.errorFill : Kit.Tokens.accent
                            border.width: packActionBtn.isFocused || packCard.isBusy ? 1.5 * root.px : 0
                            border.color: packActionBtn.isFocused ? Kit.Tokens.textStrong : (packCard.isBusy ? ThemeInk.error : "transparent")
                            readonly property bool isFocused: canvas.settings.shadersFocusZone === 2 && root.packBtnIdx === 2
                            Kit.FocusRing {
                                objectName: "packActionRing"
                                visible: packActionBtn.isFocused
                                anchors.fill: parent
                                radius: 18 * root.px
                                gap: 3 * root.px
                                thickness: 2 * root.px
                                glowColor: Kit.Tokens.glowColor
                                glowBlur: 28 * root.px
                                glowSpread: 6 * root.px
                                pixelScale: canvas.unit
                            }
                            CardLine {
                                id: packActionText
                                objectName: "packActionLabel"
                                x: 12 * root.px
                                y: (packActionBtn.height - packActionText.height) / 2
                                unit: root.px
                                boardLine: true
                                size: 15
                                weight: Font.DemiBold
                                color: packCard.isBusy ? ThemeInk.error : Kit.Tokens.overAccent
                                text: packCard.isBusy ? (root.labels?.cancelPack ?? "") : ((root.pack?.installed === true) ? (root.labels?.updatePack ?? "") : (root.labels?.downloadPack ?? ""))
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: canvas.settings.shadersPackAction()
                            }
                        }
                    }
                    Column {
                        visible: packCard.isBusy
                        width: parent.width
                        spacing: 6 * root.px
                        Rectangle {
                            id: packProgressTrack
                            objectName: "packProgressTrack"
                            width: parent.width
                            height: 6 * root.px
                            radius: 3 * root.px
                            color: ThemeInk.track
                            Rectangle {
                                objectName: "packProgressFill"
                                x: 0
                                y: 0
                                width: packProgressTrack.width * Math.max(0, Math.min(1, (root.pack?.progressPct ?? 0) / 100))
                                height: packProgressTrack.height
                                radius: 3 * root.px
                                color: Kit.Tokens.accent
                            }
                        }
                        CardLine {
                            objectName: "packProgressLabel"
                            width: parent.width
                            unit: root.px
                            boardLine: true
                            boardLineHeight: 17
                            size: 13
                            weight: Font.Normal
                            color: Kit.Tokens.muted
                            elide: Text.ElideRight
                            text: root.pack?.progressWords ?? ""
                        }
                    }
                    CardLine {
                        objectName: "packErrorLabel"
                        visible: !packCard.isBusy && packCard.hasError
                        width: parent.width
                        unit: root.px
                        boardLine: true
                        boardLineHeight: 17
                        size: 13
                        weight: Font.Normal
                        color: ThemeInk.error
                        wrapMode: Text.WordWrap
                        maximumLineCount: 2
                        elide: Text.ElideRight
                        text: root.pack?.errorWords ?? ""
                    }
                }
            }
            // Middle column top: unified 5 source pills (All | Recent | EmuSen's | libretro | ★ Favorites) (x 504, y 130, w 462, h 46).
            Rectangle {
                id: sourceSwitch
                objectName: "sourceSwitch"
                x: 504 * root.px
                y: 130 * root.px
                width: 462 * root.px
                height: 46 * root.px
                radius: 23 * root.px
                color: Kit.Tokens.inputSurface
                border.width: 1 * root.px
                border.color: ThemeInk.hairline
                Kit.EdgeFade {
                    anchors.fill: parent
                    anchors.margins: 5 * root.px
                    length: 28 * root.px
                    pixelScale: canvas.unit
                    fadeLeft: sourceStrip.contentX > 1
                    fadeRight: sourceStrip.contentX < sourceStrip.contentWidth - sourceStrip.width - 1
                    Flickable {
                    id: sourceStrip
                    anchors.fill: parent
                    // The row follows its chosen pill, kept in the middle where the row is longer than its place.
                    property real shownX: 0
                    contentX: Math.max(0, Math.min(Math.max(0, sourceStrip.contentWidth - sourceStrip.width), sourceStrip.shownX - sourceStrip.width / 2))
                    Behavior on contentX {
                        enabled: !Kit.Tokens.reducedMotion
                        NumberAnimation { duration: 120; easing.type: Easing.OutCubic }
                    }
                        contentWidth: sourceRow.width
                        contentHeight: height
                        clip: contentWidth > width
                        boundsBehavior: Flickable.StopAtBounds
                        Row {
                            id: sourceRow
                            spacing: 5 * root.px
                            Repeater {
                                model: root.model?.allSources ?? []
                                Rectangle {
                                    id: srcTab
                                    required property var modelData
                                    readonly property int srcIdx: srcTab.modelData.index ?? -1
                                    readonly property bool isActive: canvas.settings.shadersSourceIdx === srcTab.srcIdx
                                    readonly property bool isFocused: canvas.settings.shadersFocusZone === 0 && canvas.settings.shadersSourceIdx === srcTab.srcIdx
                                    objectName: srcTab.modelData.pillName ?? ""
                                    Binding {
                                        target: sourceStrip
                                        property: "shownX"
                                        value: srcTab.x + srcTab.width / 2
                                        when: srcTab.isActive
                                        restoreMode: Binding.RestoreNone
                                    }
                                    width: srcWords.width + 16 * root.px
                                    height: 36 * root.px
                                    radius: 18 * root.px
                                    color: srcTab.isActive ? Kit.Tokens.accent : "transparent"
                                    Kit.FocusRing {
                                        objectName: srcTab.modelData.ringName ?? ""
                                        visible: srcTab.isFocused
                                        anchors.fill: parent
                                        radius: 18 * root.px
                                        gap: 2 * root.px
                                        thickness: 2.5 * root.px
                                        bandRadius: 22 * root.px
                                        glowColor: Kit.Tokens.glowColor
                                        glowBlur: 24 * root.px
                                        glowSpread: 5 * root.px
                                        pixelScale: canvas.unit
                                    }
                                    CardLine {
                                        id: srcWords
                                        objectName: srcTab.modelData.textName ?? ""
                                        x: (srcTab.width - srcWords.width) / 2
                                        y: (srcTab.height - srcWords.height) / 2
                                        unit: root.px
                                        boardLine: true
                                        size: 12
                                        weight: srcTab.isActive ? Font.DemiBold : Font.Normal
                                        color: srcTab.isActive ? Kit.Tokens.overAccent : ThemeInk.body
                                        text: srcTab.modelData.text ?? ""
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: canvas.settings.shadersSource(srcTab.srcIdx)
                                    }
                                }
                            }
                        }
                    }
                }
            }
            // Middle column top: Folders filter row directly below the 5 source pills (x 504, y 184, w 462, h 34).
            Kit.EdgeFade {
                x: 504 * root.px
                y: 184 * root.px
                width: 462 * root.px
                height: 34 * root.px
                length: 28 * root.px
                pixelScale: canvas.unit
                fadeLeft: folderStrip.contentX > 1
                fadeRight: folderStrip.contentX < folderStrip.contentWidth - folderStrip.width - 1
                Flickable {
                anchors.fill: parent
                // The row follows its chosen pill, kept in the middle where the row is longer than its place.
                property real shownX: 0
                contentX: Math.max(0, Math.min(Math.max(0, folderStrip.contentWidth - folderStrip.width), folderStrip.shownX - folderStrip.width / 2))
                Behavior on contentX {
                    enabled: !Kit.Tokens.reducedMotion
                    NumberAnimation { duration: 120; easing.type: Easing.OutCubic }
                }
                    id: folderStrip
                    objectName: "shaderFolderStrip"
                    contentWidth: folderRowWrap.width
                    contentHeight: height
                    clip: contentWidth > width
                    boundsBehavior: Flickable.StopAtBounds
                    Row {
                        id: folderRowWrap
                        spacing: 6 * root.px
                        CardLine {
                            objectName: "shaderFoldersLabel"
                            anchors.verticalCenter: parent.verticalCenter
                            unit: root.px
                            boardLine: true
                            size: 13
                            weight: Font.Medium
                            color: Kit.Tokens.muted
                            text: root.labels?.foldersPrefix ?? ""
                        }
                        Repeater {
                            model: root.model?.folders ?? []
                            Rectangle {
                                id: fldPill
                                required property var modelData
                                readonly property bool isActive: fldPill.modelData.active === true
                                readonly property bool isFocused: canvas.settings.shadersFocusZone === 12 && fldPill.isActive
                                objectName: fldPill.modelData.pillName ?? ""
                                Binding {
                                    target: folderStrip
                                    property: "shownX"
                                    value: fldPill.x + fldPill.width / 2
                                    when: fldPill.isActive
                                    restoreMode: Binding.RestoreNone
                                }
                                Kit.FocusRing {
                                    objectName: fldPill.modelData.ringName ?? ""
                                    visible: fldPill.isFocused
                                    anchors.fill: parent
                                    radius: 15 * root.px
                                    gap: 2 * root.px
                                    thickness: 2 * root.px
                                    glowColor: Kit.Tokens.glowColor
                                    glowBlur: 24 * root.px
                                    glowSpread: 4 * root.px
                                    pixelScale: canvas.unit
                                }
                                width: fldTxt.width + 18 * root.px
                                height: 30 * root.px
                                radius: 15 * root.px
                                color: fldPill.isActive ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                                border.width: fldPill.isActive ? 0 : 1 * root.px
                                border.color: ThemeInk.hairline
                                CardLine {
                                    id: fldTxt
                                    anchors.centerIn: parent
                                    unit: root.px
                                    boardLine: true
                                    size: 12
                                    family: Kit.Tokens.faceCode
                                    weight: fldPill.isActive ? Font.Bold : Font.Normal
                                    color: fldPill.isActive ? Kit.Tokens.overAccent : ThemeInk.body
                                    text: fldPill.modelData.label ?? ""
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: canvas.settings.shadersCategory(fldPill.modelData.code ?? 200)
                                }
                            }
                        }
                    }
                }
            }
            // Middle column: search pill (x 504, y 226, w 462, h 44).
            Rectangle {
                id: searchPill
                objectName: "searchBar"
                x: 504 * root.px
                y: 226 * root.px
                width: 462 * root.px
                height: 44 * root.px
                radius: 22 * root.px
                color: Kit.Tokens.inputSurface
                border.width: 1 * root.px
                border.color: ThemeInk.hairline
                readonly property bool isFocused: canvas.settings.shadersFocusZone === 3
                Kit.FocusRing {
                    objectName: "searchRing"
                    visible: searchPill.isFocused
                    anchors.fill: parent
                    radius: 22 * root.px
                    gap: 3 * root.px
                    thickness: 3 * root.px
                    bandRadius: 28 * root.px
                    glowColor: Kit.Tokens.glowColor
                    glowBlur: 34 * root.px
                    glowSpread: 8 * root.px
                    pixelScale: canvas.unit
                }
                Shape {
                    id: searchIcon
                    x: 16 * root.px
                    y: 12 * root.px
                    readonly property real box: 24
                    width: searchIcon.box
                    height: searchIcon.box
                    scale: (20 * root.px) / searchIcon.box
                    transformOrigin: Item.TopLeft
                    preferredRendererType: Shape.CurveRenderer
                    ShapePath {
                        fillColor: "transparent"
                        strokeColor: Kit.Tokens.muted
                        strokeWidth: 2
                        capStyle: ShapePath.RoundCap
                        PathAngleArc { centerX: 11; centerY: 11; radiusX: 7; radiusY: 7; startAngle: 0; sweepAngle: 360 }
                        PathMove { x: 16.5; y: 16.5 }
                        PathLine { x: 21; y: 21 }
                    }
                }
                CardLine {
                    id: searchWord
                    objectName: "searchText"
                    x: 46 * root.px
                    y: (searchPill.height - searchWord.height) / 2
                    width: searchPill.width - 66 * root.px
                    unit: root.px
                    boardLine: true
                    size: 16
                    weight: Font.Normal
                    color: (root.search?.hasText === true) ? Kit.Tokens.text : Kit.Tokens.muted
                    elide: Text.ElideRight
                    text: (root.search?.hasText === true) ? (root.search?.text ?? "") : (root.search?.placeholder ?? "")
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: canvas.settings.shadersSearch()
                }
            }
            // Middle column: category filter strip (x 504, y 278, w 462, h 38).
            Kit.EdgeFade {
                x: 504 * root.px
                y: 278 * root.px
                width: 462 * root.px
                height: 38 * root.px
                length: 28 * root.px
                pixelScale: canvas.unit
                fadeLeft: categoryStrip.contentX > 1
                fadeRight: categoryStrip.contentX < categoryStrip.contentWidth - categoryStrip.width - 1
                Flickable {
                anchors.fill: parent
                // The row follows its chosen pill, kept in the middle where the row is longer than its place.
                property real shownX: 0
                contentX: Math.max(0, Math.min(Math.max(0, categoryStrip.contentWidth - categoryStrip.width), categoryStrip.shownX - categoryStrip.width / 2))
                Behavior on contentX {
                    enabled: !Kit.Tokens.reducedMotion
                    NumberAnimation { duration: 120; easing.type: Easing.OutCubic }
                }
                    id: categoryStrip
                    objectName: "categoryList"
                    contentWidth: catRowWrap.width
                    contentHeight: height
                    clip: contentWidth > width
                    boundsBehavior: Flickable.StopAtBounds
                    Row {
                        id: catRowWrap
                        spacing: 8 * root.px
                        Repeater {
                            model: catsModel
                            Rectangle {
                                id: catRow
                                required property int index
                                required property var model
                                readonly property var itemData: catRow.model.item
                                readonly property bool isActive: catRow.itemData.active === true
                                readonly property bool isFocused: canvas.settings.shadersFocusZone === 8 && canvas.settings.shadersCategoryIdx === catRow.index
                                objectName: catRow.itemData.rowName ?? ""
                                Binding {
                                    target: categoryStrip
                                    property: "shownX"
                                    value: catRow.x + catRow.width / 2
                                    when: canvas.settings.shadersCategoryIdx === catRow.index
                                    restoreMode: Binding.RestoreNone
                                }
                                width: catName.width + catCount.width + 36 * root.px
                                height: 36 * root.px
                                radius: 18 * root.px
                                color: catRow.isActive ? Kit.Tokens.accent : (catRow.isFocused ? Kit.Tokens.surfaceRaised : Kit.Tokens.inputSurface)
                                border.width: catRow.isActive ? 0 : 1 * root.px
                                border.color: ThemeInk.hairline
                                Kit.FocusRing {
                                    objectName: catRow.itemData.ringName ?? ""
                                    visible: catRow.isFocused
                                    anchors.fill: parent
                                    radius: 18 * root.px
                                    gap: 2 * root.px
                                    thickness: 2 * root.px
                                    glowColor: Kit.Tokens.glowColor
                                    glowBlur: 24 * root.px
                                    glowSpread: 4 * root.px
                                    pixelScale: canvas.unit
                                }
                                CardLine {
                                    id: catName
                                    objectName: catRow.itemData.nameName ?? ""
                                    x: 14 * root.px
                                    y: (catRow.height - catName.height) / 2
                                    unit: root.px
                                    boardLine: true
                                    size: 15
                                    weight: catRow.isActive ? Font.DemiBold : Font.Normal
                                    color: catRow.isActive ? Kit.Tokens.overAccent : ThemeInk.body
                                    text: catRow.itemData.name ?? ""
                                }
                                CardLine {
                                    id: catCount
                                    objectName: catRow.itemData.countName ?? ""
                                    x: catName.x + catName.width + 8 * root.px
                                    y: (catRow.height - catCount.height) / 2
                                    unit: root.px
                                    boardLine: true
                                    size: 13
                                    weight: Font.Normal
                                    family: Kit.Tokens.faceCode
                                    color: catRow.isActive ? Kit.Tokens.overAccent : Kit.Tokens.muted
                                    text: catRow.itemData.count ?? ""
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: canvas.settings.shadersCategory(catRow.itemData.index ?? catRow.index)
                                }
                            }
                        }
                    }
                }
            }
            // Middle column: preset list (x 504, y 324, w 462, row h 88, gap 8).
            // Rows past the list's eight fade out in the ring's room, clear of the hints.
            Kit.EdgeFade {
                x: 504 * root.px - root.reach
                y: 324 * root.px - root.reach
                width: 462 * root.px + 2 * root.reach
                height: 764 * root.px + 2 * root.reach
                length: root.reach
                pixelScale: canvas.unit
                fadeTop: !presetFlick.atYBeginning
                fadeBottom: !presetFlick.atYEnd
                ListView {
                anchors.fill: parent
                    id: presetFlick
                    objectName: "presetList"
                    topMargin: root.reach
                    bottomMargin: root.reach
                    spacing: 8 * root.px
                    clip: true
                    reuseItems: true
                    boundsBehavior: Flickable.StopAtBounds
                    interactive: presetFlick.contentHeight + 2 * root.reach > presetFlick.height
                    model: presetsModel
                    contentY: Math.max(0, Math.min(Math.max(0, presetFlick.contentHeight + 2 * root.reach - presetFlick.height), (root.focusedPresetIdx - 6) * 96 * root.px)) - root.reach
                    Behavior on contentY {
                        enabled: !Kit.Tokens.reducedMotion
                        NumberAnimation { duration: 120; easing.type: Easing.OutCubic }
                    }
                    delegate: Item {
                        id: presetSlot
                        required property int index
                        required property var model
                        readonly property var itemData: presetSlot.model.item
                        width: presetFlick.width
                        height: 88 * root.px
                        Rectangle {
                            id: presetRow
                            readonly property bool isFocused: canvas.settings.shadersFocusZone === 4 && canvas.settings.shadersFocusedPreset === presetSlot.index
                            readonly property bool isSelected: presetSlot.itemData.selected === true
                            readonly property bool isFav: presetSlot.itemData.favourite === true
                            readonly property bool drawScan: presetSlot.itemData.scanlines === true
                            objectName: presetSlot.itemData.rowName ?? ""
                            x: root.reach
                            y: 0
                            width: 462 * root.px
                            height: 88 * root.px
                            radius: 16 * root.px
                            color: presetRow.isFocused ? Kit.Tokens.surfaceRaised : "transparent"
                            border.width: (!presetRow.isFocused && presetRow.isSelected) ? 1 * root.px : 0
                            border.color: ThemeInk.pillBorder
                            Kit.FocusRing {
                                objectName: presetSlot.itemData.ringName ?? ""
                                visible: presetRow.isFocused
                                anchors.fill: parent
                                radius: 16 * root.px
                                gap: 3 * root.px
                                thickness: 3 * root.px
                                bandRadius: 22 * root.px
                                glowColor: Kit.Tokens.glowColor
                                glowBlur: 34 * root.px
                                glowSpread: 8 * root.px
                                pixelScale: canvas.unit
                            }
                            Rectangle {
                                id: swatchBox
                                x: 14 * root.px
                                y: 13 * root.px
                                width: 84 * root.px
                                height: 62 * root.px
                                radius: 8 * root.px
                                color: Kit.Tokens.inputSurface
                                clip: true
                                Rectangle {
                                    x: 52 * root.px
                                    y: 8 * root.px
                                    width: 18 * root.px
                                    height: 18 * root.px
                                    color: Kit.Tokens.accent
                                }
                                Rectangle {
                                    x: 0
                                    y: 38 * root.px
                                    width: swatchBox.width
                                    height: 24 * root.px
                                    color: Kit.Tokens.success
                                }
                                Repeater {
                                    model: presetRow.drawScan ? 10 : 0
                                    Rectangle {
                                        id: scanBar
                                        required property int index
                                        x: 0
                                        y: scanBar.index * 6 * root.px
                                        width: swatchBox.width
                                        height: 2 * root.px
                                        color: ThemeInk.shadowSoft
                                    }
                                }
                            }
                            CardLine {
                                id: pName
                                objectName: presetSlot.itemData.nameName ?? ""
                                x: 114 * root.px
                                y: 18.5 * root.px
                                width: (presetRow.isFav ? 292 : 326) * root.px
                                unit: root.px
                                boardLine: true
                                size: 21
                                weight: Font.DemiBold
                                color: Kit.Tokens.text
                                elide: Text.ElideRight
                                text: presetSlot.itemData.name ?? ""
                            }
                            CardLine {
                                id: pMeta
                                objectName: presetSlot.itemData.metaName ?? ""
                                x: 114 * root.px
                                y: 48.5 * root.px
                                width: Math.max(60 * root.px, pBadges.x - pMeta.x - 10 * root.px)
                                unit: root.px
                                boardLine: true
                                size: 16
                                weight: Font.Normal
                                color: Kit.Tokens.muted
                                elide: Text.ElideRight
                                text: presetSlot.itemData.meta ?? ""
                            }
                            Row {
                                id: pBadges
                                anchors.right: parent.right
                                anchors.rightMargin: 46 * root.px
                                y: 49 * root.px
                                spacing: 6 * root.px
                                CardLine {
                                    objectName: "shaderRowCost." + presetSlot.index
                                    anchors.verticalCenter: parent.verticalCenter
                                    unit: root.px
                                    boardLine: true
                                    size: 12
                                    family: Kit.Tokens.faceCode
                                    color: ThemeInk.dim
                                    text: presetSlot.itemData.gpuCost ?? ""
                                }
                                Rectangle {
                                    objectName: "shaderRowSpirv." + presetSlot.index
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: spirvTxt.width + 12 * root.px
                                    height: 20 * root.px
                                    radius: 10 * root.px
                                    color: presetSlot.itemData.spirvCached === true ? ThemeInk.successFill : ThemeInk.glassPill
                                    border.width: 1 * root.px
                                    border.color: presetSlot.itemData.spirvCached === true ? ThemeInk.success : ThemeInk.hairline
                                    CardLine {
                                        id: spirvTxt
                                        anchors.centerIn: parent
                                        unit: root.px
                                        boardLine: true
                                        size: 10
                                        weight: Font.Bold
                                        color: presetSlot.itemData.spirvCached === true ? ThemeInk.success : Kit.Tokens.muted
                                        text: presetSlot.itemData.spirvLabel ?? ""
                                    }
                                }
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: canvas.settings.shadersFocusPreset(presetSlot.itemData.index ?? presetSlot.index, true)
                            }
                            Item {
                                id: starBtn
                                objectName: presetSlot.itemData.starName ?? ""
                                visible: presetRow.isFav || presetRow.isFocused
                                x: 422 * root.px
                                y: 32 * root.px
                                width: 24 * root.px
                                height: 24 * root.px
                                Shape {
                                    id: starShape
                                    readonly property real box: 24
                                    width: starShape.box
                                    height: starShape.box
                                    scale: (24 * root.px) / starShape.box
                                    transformOrigin: Item.TopLeft
                                    preferredRendererType: Shape.CurveRenderer
                                    ShapePath {
                                        fillColor: presetRow.isFav ? ThemeInk.rose : "transparent"
                                        strokeColor: presetRow.isFav ? ThemeInk.rose : ThemeInk.pillBorder
                                        strokeWidth: 1.4
                                        joinStyle: ShapePath.RoundJoin
                                        startX: 12; startY: 3
                                        PathLine { x: 14.6; y: 8.6 }
                                        PathLine { x: 20.6; y: 9.3 }
                                        PathLine { x: 16.1; y: 13.4 }
                                        PathLine { x: 17.4; y: 19.4 }
                                        PathLine { x: 12; y: 16.4 }
                                        PathLine { x: 6.6; y: 19.4 }
                                        PathLine { x: 7.9; y: 13.4 }
                                        PathLine { x: 3.4; y: 9.3 }
                                        PathLine { x: 9.4; y: 8.6 }
                                        PathLine { x: 12; y: 3 }
                                    }
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: canvas.settings.shadersToggleFavourite(presetSlot.itemData.index ?? presetSlot.index)
                                }
                            }
                        }
                    }
                    CardLine {
                        objectName: "presetEmptyText"
                        visible: presetsModel.count === 0
                        x: root.reach + 16 * root.px
                        y: root.reach + 24 * root.px
                        width: 430 * root.px
                        unit: root.px
                        boardLine: true
                        size: 18
                        weight: Font.Normal
                        color: Kit.Tokens.muted
                        wrapMode: Text.WordWrap
                        text: root.model?.emptyListText ?? ""
                    }
                }
            }
            // Right column header: active console & preset summary (x 994, y 130, w 830, h 40).
            Item {
                objectName: "shadersConsoleBanner"
                x: root.asideX
                y: 130 * root.px
                width: root.asideWidth
                height: 40 * root.px
                CardLine {
                    id: headingLine
                    objectName: "presetHeading"
                    x: 0
                    y: (parent.height - headingLine.height) / 2
                    width: 390 * root.px
                    unit: root.px
                    boardLine: true
                    size: 28
                    weight: Font.DemiBold
                    color: Kit.Tokens.text
                    elide: Text.ElideRight
                    text: root.preview?.heading ?? ""
                }
                CardLine {
                    id: subtitleLine
                    objectName: "presetSubtitle"
                    x: parent.width - subtitleLine.width
                    y: (parent.height - subtitleLine.height) / 2
                    width: parent.width - 400 * root.px
                    unit: root.px
                    boardLine: true
                    size: 16
                    weight: Font.Normal
                    horizontalAlignment: Text.AlignRight
                    color: ThemeInk.body
                    elide: Text.ElideRight
                    text: root.preview?.consoleSummary ?? ""
                }
            }
            // Right column: live Serenity Vulkan before/after split preview (x 994, y 180, 830x450).
            Item {
                id: previewBox
                objectName: "previewBox"
                x: root.asideX
                y: 180 * root.px
                width: root.asideWidth
                height: root.previewHeight
                Kit.Glow {
                    objectName: "previewGlow"
                    anchors.fill: parent
                    radius: 20 * root.px
                    color: ThemeInk.glowWeak
                    blur: 70 * root.px
                    spread: 12 * root.px
                    pixelScale: canvas.unit
                }
                Rectangle {
                    objectName: "previewRim"
                    x: -2 * root.px
                    y: -2 * root.px
                    width: previewBox.width + 4 * root.px
                    height: previewBox.height + 4 * root.px
                    radius: 22 * root.px
                    color: "transparent"
                    border.width: 2 * root.px
                    border.color: ThemeInk.coronaSoft
                }
                Item {
                    id: previewLayers
                    objectName: "previewLayers"
                    anchors.fill: parent
                    Rectangle {
                        anchors.fill: parent
                        color: Kit.Tokens.surface
                    }
                    Image {
                        id: unfilteredPic
                        objectName: "previewUnfiltered"
                        anchors.fill: parent
                        source: canvas.settings.shaderPreviewSource
                        fillMode: Image.PreserveAspectCrop
                        smooth: false
                        cache: false
                    }
                    Item {
                        id: filteredClip
                        objectName: "previewFilteredClip"
                        x: root.splitPx
                        y: 0
                        width: Math.max(0, previewBox.width - root.splitPx)
                        height: previewBox.height
                        clip: true
                        visible: root.hasFiltered && canvas.settings.shaderPreviewFeed !== 0
                        Kit.GamePicture {
                            id: filteredPic
                            objectName: "previewFiltered"
                            x: -root.splitPx
                            y: 0
                            width: previewBox.width
                            height: previewBox.height
                            feed: canvas.settings.shadersShown ? canvas.settings.shaderPreviewFeed : 0
                            live: false
                        }
                    }
                    Connections {
                        target: canvas.settings
                        function onShaderPreviewReady() { filteredPic.update() }
                    }
                }
                ShaderEffectSource {
                    id: previewTex
                    sourceItem: previewLayers
                    hideSource: true
                    live: true
                    visible: false
                    textureSize: Qt.size(Math.max(1, Math.ceil(previewBox.width)), Math.max(1, Math.ceil(previewBox.height)))
                }
                Shape {
                    objectName: "previewClipped"
                    anchors.fill: parent
                    preferredRendererType: Shape.CurveRenderer
                    ShapePath {
                        strokeColor: "transparent"
                        fillColor: "transparent"
                        fillItem: previewTex
                        fillTransform: PlanarTransform.fromScale(previewBox.width / Math.max(1, previewTex.textureSize.width), previewBox.height / Math.max(1, previewTex.textureSize.height))
                        PathRectangle {
                            width: previewBox.width
                            height: previewBox.height
                            radius: 20 * root.px
                        }
                    }
                }
                Rectangle {
                    objectName: "previewDivider"
                    x: root.splitPx - 2 * root.px
                    y: 0
                    width: 4 * root.px
                    height: previewBox.height
                    color: Kit.Tokens.coronaColor
                    Kit.Glow {
                        anchors.fill: parent
                        color: ThemeInk.coronaGlowMid
                        blur: 22 * root.px
                        spread: 4 * root.px
                        pixelScale: canvas.unit
                    }
                }
                Rectangle {
                    objectName: "previewHandle"
                    x: root.splitPx - 30 * root.px
                    y: (previewBox.height - 60 * root.px) / 2
                    width: 60 * root.px
                    height: 60 * root.px
                    radius: 30 * root.px
                    color: Kit.Tokens.surface
                    border.width: 2 * root.px
                    border.color: Kit.Tokens.coronaColor
                    Kit.Glow {
                        anchors.fill: parent
                        radius: 30 * root.px
                        color: Kit.Tokens.coronaGlowColor
                        blur: 26 * root.px
                        spread: 6 * root.px
                        pixelScale: canvas.unit
                    }
                    Shape {
                        id: handleShape
                        anchors.centerIn: parent
                        readonly property real box: 24
                        width: handleShape.box
                        height: handleShape.box
                        scale: (30 * root.px) / handleShape.box
                        transformOrigin: Item.Center
                        preferredRendererType: Shape.CurveRenderer
                        ShapePath {
                            fillColor: "transparent"
                            strokeColor: Kit.Tokens.coronaColor
                            strokeWidth: 2
                            capStyle: ShapePath.RoundCap
                            joinStyle: ShapePath.RoundJoin
                            startX: 9; startY: 7
                            PathLine { x: 4; y: 12 }
                            PathLine { x: 9; y: 17 }
                            PathMove { x: 15; y: 7 }
                            PathLine { x: 20; y: 12 }
                            PathLine { x: 15; y: 17 }
                        }
                    }
                }
                Rectangle {
                    id: beforeBadge
                    objectName: "previewBeforePill"
                    x: 16 * root.px
                    y: 16 * root.px
                    width: beforeWord.width + 28 * root.px
                    height: 38 * root.px
                    radius: 19 * root.px
                    color: ThemeInk.glassPill
                    CardLine {
                        id: beforeWord
                        objectName: "previewBeforeWords"
                        x: 14 * root.px
                        y: (beforeBadge.height - beforeWord.height) / 2
                        unit: root.px
                        boardLine: true
                        size: 17
                        weight: Font.Normal
                        color: Kit.Tokens.text
                        text: root.labels?.noFilter ?? ""
                    }
                }
                Rectangle {
                    id: afterBadge
                    objectName: "previewAfterPill"
                    x: previewBox.width - 16 * root.px - afterBadge.width
                    y: 16 * root.px
                    width: afterWord.width + 28 * root.px
                    height: 38 * root.px
                    radius: 19 * root.px
                    color: Kit.Tokens.accent
                    CardLine {
                        id: afterWord
                        objectName: "previewAfterWords"
                        x: 14 * root.px
                        y: (afterBadge.height - afterWord.height) / 2
                        unit: root.px
                        boardLine: true
                        size: 17
                        weight: Font.DemiBold
                        color: Kit.Tokens.overAccent
                        text: (canvas.settings.shadersComparing || !(root.preview?.hasShader === true)) ? (root.labels?.noFilter ?? "") : (root.preview?.activeHeading ?? "")
                    }
                }
                Rectangle {
                    id: scrubBadge
                    objectName: "previewScrubPill"
                    visible: (root.preview?.splitHint ?? "").length > 0
                    x: previewBox.width - 16 * root.px - scrubBadge.width
                    y: previewBox.height - 16 * root.px - scrubBadge.height
                    width: scrubWords.width + 28 * root.px
                    height: 34 * root.px
                    radius: 17 * root.px
                    color: ThemeInk.glassPill
                    border.width: 1 * root.px
                    border.color: ThemeInk.hairline
                    CardLine {
                        id: scrubWords
                        objectName: "previewScrubWords"
                        x: 14 * root.px
                        y: (scrubBadge.height - scrubWords.height) / 2
                        unit: root.px
                        boardLine: true
                        boardLineHeight: 18
                        size: 14
                        weight: Font.Normal
                        color: Kit.Tokens.muted
                        text: root.preview?.splitHint ?? ""
                    }
                }
                // GPU ms + SPIR-V Cached badge under the filter's name, clear of the split line.
                Rectangle {
                    id: previewSpirvBadge
                    objectName: "previewSpirvPill"
                    x: previewBox.width - 16 * root.px - previewSpirvBadge.width
                    y: afterBadge.y + afterBadge.height + 8 * root.px
                    width: previewSpirvRow.implicitWidth + 24 * root.px
                    height: 34 * root.px
                    radius: 17 * root.px
                    color: ThemeInk.glassPill
                    border.width: 1 * root.px
                    border.color: root.preview?.spirvCached === true ? ThemeInk.success : ThemeInk.hairline
                    Row {
                        id: previewSpirvRow
                        anchors.centerIn: parent
                        spacing: 8 * root.px
                        CardLine {
                            anchors.verticalCenter: parent.verticalCenter
                            unit: root.px
                            boardLine: true
                            size: 13
                            family: Kit.Tokens.faceCode
                            color: Kit.Tokens.text
                            text: root.preview?.gpuCost ?? ""
                        }
                        CardLine {
                            anchors.verticalCenter: parent.verticalCenter
                            unit: root.px
                            boardLine: true
                            size: 12
                            weight: Font.Bold
                            color: root.preview?.spirvCached === true ? ThemeInk.success : Kit.Tokens.muted
                            text: root.preview?.spirvLabel ?? ""
                        }
                    }
                }
                MouseArea {
                    id: splitMouse
                    anchors.fill: parent
                    cursorShape: Qt.SplitHCursor
                    onPressed: (mouse) => canvas.settings.shadersSetSplit(mouse.x / previewBox.width)
                    onPositionChanged: (mouse) => { if (splitMouse.pressed) canvas.settings.shadersSetSplit(mouse.x / previewBox.width) }
                }
                // Interactive Compare Split % slider at bottom-left of preview stage.
                Rectangle {
                    id: compareSplitBar
                    objectName: "compareSplitSlider"
                    x: 16 * root.px
                    y: previewBox.height - 16 * root.px - height
                    width: 392 * root.px
                    height: 36 * root.px
                    radius: 18 * root.px
                    color: ThemeInk.glassPill
                    border.width: 1 * root.px
                    border.color: ThemeInk.hairline
                    CardLine {
                        id: splitLbl
                        x: 14 * root.px
                        y: (compareSplitBar.height - splitLbl.height) / 2
                        unit: root.px
                        boardLine: true
                        size: 13
                        weight: Font.DemiBold
                        color: Kit.Tokens.text
                        text: root.labels?.compareSplit ?? ""
                    }
                    Rectangle {
                        id: compareTrack
                        x: splitLbl.x + splitLbl.width + 12 * root.px
                        y: (compareSplitBar.height - height) / 2
                        width: compareSplitBar.width - x - 58 * root.px
                        height: 6 * root.px
                        radius: 3 * root.px
                        color: ThemeInk.track
                        Rectangle {
                            width: compareTrack.width * Math.max(0, Math.min(1, root.splitRatio))
                            height: compareTrack.height
                            radius: 3 * root.px
                            color: Kit.Tokens.coronaColor
                        }
                        Rectangle {
                            x: compareTrack.width * Math.max(0, Math.min(1, root.splitRatio)) - 7 * root.px
                            y: -4 * root.px
                            width: 14 * root.px
                            height: 14 * root.px
                            radius: 7 * root.px
                            color: Kit.Tokens.surface
                            border.width: 2 * root.px
                            border.color: Kit.Tokens.coronaColor
                        }
                    }
                    CardLine {
                        id: splitPctTxt
                        objectName: "compareSplitPct"
                        x: compareSplitBar.width - width - 14 * root.px
                        y: (compareSplitBar.height - splitPctTxt.height) / 2
                        unit: root.px
                        boardLine: true
                        size: 13
                        weight: Font.Bold
                        family: Kit.Tokens.faceCode
                        color: Kit.Tokens.coronaColor
                        text: Math.round(root.splitRatio * 100) + (root.preview.percentSign ?? "")
                    }
                    MouseArea {
                        id: compareBarMouse
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onPressed: (mouse) => canvas.settings.shadersSetSplit((mouse.x - compareTrack.x) / Math.max(1, compareTrack.width))
                        onPositionChanged: (mouse) => { if (compareBarMouse.pressed) canvas.settings.shadersSetSplit((mouse.x - compareTrack.x) / Math.max(1, compareTrack.width)) }
                    }
                }
            }
            // Right column bottom: inline parameter search, reset, and dynamic parameter list (x 994, y 646, w 830, h 444).
            Item {
                id: asideArea
                objectName: "shadersAside"
                x: root.asideX
                y: previewBox.y + previewBox.height + 16 * root.px
                width: root.asideWidth
                height: 1090 * root.px - asideArea.y
                Item {
                    id: paramToolbar
                    objectName: "paramToolbar"
                    x: 0
                    y: 0
                    width: asideArea.width
                    height: 44 * root.px
                    Rectangle {
                        id: paramSearchBox
                        objectName: "paramSearchBar"
                        readonly property bool isFocused: canvas.settings.shadersFocusZone === 5 && root.paramBtnIdx === 0
                        x: 0
                        y: 0
                        width: 450 * root.px
                        height: 44 * root.px
                        radius: 22 * root.px
                        color: Kit.Tokens.inputSurface
                        border.width: 1 * root.px
                        border.color: paramSearchBox.isFocused ? Kit.Tokens.accent : ThemeInk.hairline
                        Kit.FocusRing {
                            objectName: "paramSearchRing"
                            visible: paramSearchBox.isFocused
                            anchors.fill: parent
                            radius: 22 * root.px
                            gap: 2 * root.px
                            thickness: 2 * root.px
                            glowColor: Kit.Tokens.glowColor
                            glowBlur: 24 * root.px
                            glowSpread: 4 * root.px
                            pixelScale: canvas.unit
                        }
                        CardLine {
                            objectName: "paramSearchWords"
                            x: 18 * root.px
                            y: (paramSearchBox.height - height) / 2
                            width: paramSearchBox.width - 36 * root.px
                            unit: root.px
                            boardLine: true
                            size: 16
                            weight: Font.Normal
                            color: (root.paramsMeta?.hasSearch === true) ? Kit.Tokens.text : Kit.Tokens.muted
                            elide: Text.ElideRight
                            text: root.labels?.paramSearchPlaceholder ?? ""
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: canvas.settings.shadersSearchParams()
                        }
                    }
                    Rectangle {
                        id: modPill
                        objectName: "paramModifiedPill"
                        x: 464 * root.px
                        y: 4 * root.px
                        width: modWord.width + 24 * root.px
                        height: 36 * root.px
                        radius: 18 * root.px
                        color: (root.paramsMeta?.modified ?? 0) > 0 ? ThemeInk.attentionFill : Kit.Tokens.inputSurface
                        border.width: 1 * root.px
                        border.color: (root.paramsMeta?.modified ?? 0) > 0 ? Kit.Tokens.coronaColor : ThemeInk.hairline
                        CardLine {
                            id: modWord
                            anchors.centerIn: parent
                            unit: root.px
                            boardLine: true
                            size: 14
                            weight: Font.DemiBold
                            color: (root.paramsMeta?.modified ?? 0) > 0 ? Kit.Tokens.coronaColor : Kit.Tokens.muted
                            text: root.labels?.paramModified ?? ""
                        }
                    }
                    Rectangle {
                        id: paramResetBox
                        objectName: "paramResetButton"
                        readonly property bool isFocused: canvas.settings.shadersFocusZone === 5 && root.paramBtnIdx === 1
                        x: asideArea.width - width
                        y: 0
                        width: paramResetWord.width + 32 * root.px
                        height: 44 * root.px
                        radius: 22 * root.px
                        color: Kit.Tokens.surfaceRaised
                        border.width: 1.5 * root.px
                        border.color: paramResetBox.isFocused ? Kit.Tokens.accent : ThemeInk.pillBorder
                        Kit.FocusRing {
                            objectName: "paramResetRing"
                            visible: paramResetBox.isFocused
                            anchors.fill: parent
                            radius: 22 * root.px
                            gap: 2 * root.px
                            thickness: 2 * root.px
                            glowColor: Kit.Tokens.glowColor
                            glowBlur: 24 * root.px
                            glowSpread: 4 * root.px
                            pixelScale: canvas.unit
                        }
                        CardLine {
                            id: paramResetWord
                            objectName: "paramResetLabel"
                            x: 16 * root.px
                            y: (paramResetBox.height - paramResetWord.height) / 2
                            unit: root.px
                            boardLine: true
                            size: 15
                            weight: Font.DemiBold
                            color: Kit.Tokens.text
                            text: root.labels?.paramReset ?? ""
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: canvas.settings.shadersResetParams()
                        }
                    }
                }
                Kit.EdgeFade {
                    x: 0
                    y: 56 * root.px
                    width: asideArea.width
                    height: asideArea.height - 56 * root.px
                    length: 28 * root.px
                    pixelScale: canvas.unit
                    fadeTop: !slidersList.atYBeginning
                    fadeBottom: !slidersList.atYEnd
                    ListView {
                    anchors.fill: parent
                        id: slidersList
                        objectName: "slidersRow"
                        visible: slidersModel.count > 0
                        spacing: 8 * root.px
                        clip: true
                        reuseItems: true
                        boundsBehavior: Flickable.StopAtBounds
                        readonly property int targetFocusIdx: canvas.settings.shadersFocusZone === 6 ? canvas.settings.shadersFocusedSlider : -1
                        model: slidersModel
                        Binding {
                            target: slidersList
                            property: "currentIndex"
                            value: slidersList.targetFocusIdx
                        }
                        onCurrentIndexChanged: if (slidersList.currentIndex >= 0) slidersList.positionViewAtIndex(slidersList.currentIndex, ListView.Contain)
                        delegate: Item {
                            id: slCol
                            required property int index
                            required property var model
                            readonly property var itemData: slCol.model.item
                            readonly property bool isHeading: slCol.itemData.isHeading === true
                            readonly property bool isSlider: slCol.itemData.isSlider === true
                            readonly property bool isChoice: slCol.itemData.isChoice === true
                            readonly property bool isSwitch: slCol.itemData.isSwitch === true
                            readonly property int itemSlot: slCol.itemData.slot ?? slCol.index
                            readonly property bool isFocused: !slCol.isHeading && canvas.settings.shadersFocusZone === 6 && canvas.settings.shadersFocusedSlider === slCol.itemSlot
                            readonly property real fillNorm: slCol.itemData.ratio ?? 0
                            objectName: slCol.itemData.boxName ?? ""
                            width: slidersList.width
                            height: slCol.isHeading ? 28 * root.px : (slCol.isSlider ? 54 * root.px : 46 * root.px)
                            CardLine {
                                visible: slCol.isHeading
                                x: 4 * root.px
                                y: 6 * root.px
                                width: slCol.width - 8 * root.px
                                unit: root.px
                                boardLine: true
                                size: 12
                                weight: Font.Bold
                                spacing: 1.4
                                capitalization: Font.AllUppercase
                                color: Kit.Tokens.coronaColor
                                text: slCol.itemData.label ?? ""
                            }
                            Kit.FocusRing {
                                objectName: slCol.itemData.ringName ?? ""
                                visible: slCol.isFocused
                                anchors.fill: slBox
                                radius: 12 * root.px
                                gap: 2 * root.px
                                thickness: 2 * root.px
                                glowColor: Kit.Tokens.glowColor
                                glowBlur: 24 * root.px
                                glowSpread: 5 * root.px
                                pixelScale: canvas.unit
                            }
                            Rectangle {
                                id: slBox
                                visible: !slCol.isHeading
                                anchors.fill: parent
                                radius: 12 * root.px
                                color: slCol.isFocused ? Kit.Tokens.surfaceRaised : Kit.Tokens.inputSurface
                                border.width: 1 * root.px
                                border.color: ThemeInk.hairline
                            }
                            CardLine {
                                id: slLabel
                                visible: !slCol.isHeading
                                objectName: slCol.itemData.labelName ?? ""
                                x: 16 * root.px
                                y: slCol.isSlider ? 6 * root.px : (slCol.height - slLabel.height) / 2
                                width: slCol.isSlider ? (slCol.width - slVal.width - 42 * root.px) : (slCol.width - 260 * root.px)
                                unit: root.px
                                boardLine: true
                                size: 16
                                weight: Font.DemiBold
                                color: Kit.Tokens.text
                                elide: Text.ElideRight
                                text: slCol.itemData.displayLabel ?? slCol.itemData.label ?? ""
                            }
                            CardLine {
                                id: slVal
                                objectName: slCol.itemData.valName ?? ""
                                visible: !slCol.isHeading && !slCol.isChoice
                                x: slCol.isSlider ? (slCol.width - slVal.width - 16 * root.px) : (slCol.width - slVal.width - 68 * root.px)
                                y: slCol.isSlider ? 6 * root.px : (slCol.height - slVal.height) / 2
                                unit: root.px
                                boardLine: true
                                size: 15
                                weight: Font.Normal
                                family: Kit.Tokens.faceCode
                                color: slCol.itemData.modified === true ? Kit.Tokens.coronaColor : ThemeInk.body
                                text: slCol.itemData.value ?? ""
                            }
                            Row {
                                visible: !slCol.isHeading && slCol.isChoice
                                anchors.right: parent.right
                                anchors.rightMargin: 16 * root.px
                                y: (slCol.height - height) / 2
                                spacing: 12 * root.px
                                CardLine {
                                    unit: root.px
                                    boardLine: true
                                    size: 15
                                    weight: Font.DemiBold
                                    color: Kit.Tokens.accent
                                    text: root.labels?.stepLeft ?? ""
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: canvas.settings.shadersStepSlider(slCol.itemSlot, -1)
                                    }
                                }
                                CardLine {
                                    unit: root.px
                                    boardLine: true
                                    size: 15
                                    weight: Font.DemiBold
                                    color: slCol.itemData.modified === true ? Kit.Tokens.coronaColor : Kit.Tokens.text
                                    text: slCol.itemData.value ?? ""
                                }
                                CardLine {
                                    unit: root.px
                                    boardLine: true
                                    size: 15
                                    weight: Font.DemiBold
                                    color: Kit.Tokens.accent
                                    text: root.labels?.stepRight ?? ""
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: canvas.settings.shadersStepSlider(slCol.itemSlot, 1)
                                    }
                                }
                            }
                            Rectangle {
                                id: slTrack
                                visible: !slCol.isHeading && slCol.isSlider
                                x: 16 * root.px
                                y: 34 * root.px
                                width: slCol.width - 32 * root.px
                                height: 6 * root.px
                                radius: 3 * root.px
                                color: ThemeInk.track
                                Rectangle {
                                    x: 0
                                    y: 0
                                    width: slTrack.width * slCol.fillNorm
                                    height: slTrack.height
                                    radius: 3 * root.px
                                    color: Kit.Tokens.accent
                                }
                                Rectangle {
                                    objectName: slCol.itemData.knobName ?? ""
                                    x: slTrack.width * slCol.fillNorm - 9 * root.px
                                    y: -6 * root.px
                                    width: 18 * root.px
                                    height: 18 * root.px
                                    radius: 9 * root.px
                                    color: Kit.Tokens.surface
                                    border.width: 2.5 * root.px
                                    border.color: Kit.Tokens.accent
                                }
                            }
                            Rectangle {
                                visible: !slCol.isHeading && slCol.isSwitch
                                x: slCol.width - 56 * root.px
                                y: (slCol.height - height) / 2
                                width: 40 * root.px
                                height: 22 * root.px
                                radius: 11 * root.px
                                color: slCol.itemData.on === true ? Kit.Tokens.accent : ThemeInk.track
                                Rectangle {
                                    x: slCol.itemData.on === true ? 20 * root.px : 2 * root.px
                                    y: 2 * root.px
                                    width: 18 * root.px
                                    height: 18 * root.px
                                    radius: 9 * root.px
                                    color: Kit.Tokens.overAccent
                                }
                            }
                            MouseArea {
                                id: sliderMouse
                                visible: !slCol.isHeading && !slCol.isChoice
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onPressed: (mouse) => {
                                    if (slCol.isSlider) canvas.settings.shadersSlideSlider(slCol.itemSlot, (mouse.x - 16 * root.px) / slTrack.width)
                                    else canvas.settings.shadersStepSlider(slCol.itemSlot, 1)
                                }
                                onPositionChanged: (mouse) => {
                                    if (sliderMouse.pressed && slCol.isSlider) canvas.settings.shadersSlideSlider(slCol.itemSlot, (mouse.x - 16 * root.px) / slTrack.width)
                                }
                            }
                        }
                        footer: Item {
                            width: slidersList.width
                            height: root.model?.allSettings?.visible === true ? 54 * root.px : 0
                            Rectangle {
                                id: allParamsBtn
                                objectName: "allParamsButton"
                                visible: root.model?.allSettings?.visible === true
                                readonly property bool isFocused: canvas.settings.shadersFocusZone === 7
                                x: 0
                                y: 10 * root.px
                                width: parent.width
                                height: 42 * root.px
                                radius: 12 * root.px
                                color: allParamsBtn.isFocused ? Kit.Tokens.accent : Kit.Tokens.surfaceRaised
                                border.width: 1 * root.px
                                border.color: allParamsBtn.isFocused ? Kit.Tokens.accent : ThemeInk.pillBorder
                                Kit.FocusRing {
                                    objectName: "allParamsRing"
                                    visible: allParamsBtn.isFocused
                                    anchors.fill: parent
                                    radius: 12 * root.px
                                    gap: 2 * root.px
                                    thickness: 2 * root.px
                                    glowColor: Kit.Tokens.glowColor
                                    glowBlur: 24 * root.px
                                    glowSpread: 4 * root.px
                                    pixelScale: canvas.unit
                                }
                                CardLine {
                                    objectName: "allParamsLabel"
                                    anchors.centerIn: parent
                                    unit: root.px
                                    boardLine: true
                                    size: 15
                                    weight: Font.DemiBold
                                    color: allParamsBtn.isFocused ? Kit.Tokens.overAccent : Kit.Tokens.coronaColor
                                    text: root.model?.allSettings?.text ?? ""
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        canvas.settings.shadersCategory(1000)
                                        canvas.settings.shadersKeyNav(4)
                                    }
                                }
                            }
                        }
                    }
                }
                CardLine {
                    objectName: "paramsEmptyText"
                    visible: slidersModel.count === 0
                    x: 0
                    y: 72 * root.px
                    width: asideArea.width
                    unit: root.px
                    boardLine: true
                    size: 16
                    weight: Font.Normal
                    color: Kit.Tokens.muted
                    wrapMode: Text.WordWrap
                    text: root.paramsMeta?.emptyText ?? ""
                }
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
