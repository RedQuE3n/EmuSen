pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Shared Eclipse Cards frame: left corona disc, Menu or standard header + nav, detail card, status pill, and footer bar (boards #5, #44-#46, Pause Card).
FocusScope {
    id: root
    required property var controller
    required property var rows
    property string title
    property string breadcrumb
    property string subtitle
    property string badge
    property string footer
    property int current: 0
    property var paneLines
    property var paneMuted
    property string panePicture
    property string paneCaption
    property string paneCore
    property int panePlanet: -3
    property string paneStatus
    property bool paneStatusOk: false
    property bool paneDrawn: false
    property real paneHeight: 0
    property color scrimColor: Kit.Tokens.scrim
    property bool menu: false
    property bool pauseDrawer: false
    property var quickStrip: null
    property var drawerLabels: null
    property bool hasContinue: false
    property string continueTitle
    property string continueSubtitle
    property string continuePicture
    property string positionLine
    property int battery: -1
    property string clockText
    property HelpModel help
    property int padFamily: Kit.Families.Xbox
    property real slide: 0
    property real pixelScale: 1
    readonly property real boardHeight: 1200
    readonly property real unit: Kit.CanvasUnits.designHeight / root.boardHeight
    readonly property bool paneShown: !root.menu && ((root.paneLines?.length ?? 0) > 0 || root.paneCore.length > 0 || root.paneStatus.length > 0 || root.panePicture.length > 0 || root.paneCaption.length > 0 || root.paneDrawn)
    readonly property alias paneSlot: paneArea
    readonly property alias list: list
    signal chosen(int index)
    signal stepped(int index, int by, bool held)
    signal focused(int index)
    signal keyed(int key)
    signal quickStripStepped(int delta)
    signal quickSlotSaved(int slot)
    signal quickSlotLoaded(int slot)
    onCurrentChanged: if (list.currentIndex !== root.current) list.currentIndex = root.current
    onQuickStripChanged: {
        const n = (root.quickStrip?.slots ?? []).length
        if (n > 0 && quickStateStrip.stripSlot >= n) quickStateStrip.stripSlot = n - 1
    }
    onVisibleChanged: if (root.visible) list.focus = true
    onPauseDrawerChanged: if (!root.pauseDrawer && quickStripControl.activeFocus) {
        list.focus = true
        list.forceActiveFocus()
    }
    Rectangle {
        objectName: "AdaptiveCardScrim"
        anchors.fill: parent
        color: root.scrimColor
    }
    Item {
        id: leftSlide
        x: -(760 * root.unit) * root.slide
        width: root.width
        height: root.height
        Kit.CoronaDisc {
            id: disc
            objectName: "cardDisc"
            visible: !root.pauseDrawer
            x: (root.menu ? -2440 : -2400) * root.unit
            y: -960 * root.unit
            width: 3120 * root.unit
            height: 3120 * root.unit
            fill: Kit.Tokens.surface
            pixelScale: root.pixelScale
        }
        Rectangle {
            id: drawerBackdrop
            objectName: "pauseDrawerBg"
            visible: root.pauseDrawer
            x: 32 * root.unit
            y: 28 * root.unit
            width: 540 * root.unit
            height: 1072 * root.unit
            radius: 26 * root.unit
            color: Qt.alpha(Kit.Tokens.surface, 0.94)
            border.width: 1 * root.unit
            border.color: ThemeInk.hairline
        }
        Item {
            id: section
            objectName: "cardSection"
            x: (root.pauseDrawer ? 56 : 72) * root.unit
            y: (root.pauseDrawer ? 52 : (root.menu ? 72 : 64)) * root.unit
            width: (root.pauseDrawer ? 492 : (root.menu ? 520 : 560)) * root.unit
            height: root.pauseDrawer ? 1024 * root.unit : root.height - (root.menu ? 144 : 174) * root.unit
            Item {
                id: menuHeader
                objectName: "menuHeader"
                visible: root.menu
                x: 0
                y: 0
                width: section.width
                height: 43 * root.unit
                Item {
                    id: menuMark
                    objectName: "menuMark"
                    readonly property color ink: Kit.Tokens.accent
                    x: 0
                    y: (menuHeader.height - height) / 2
                    width: 34 * root.unit
                    height: 34 * root.unit
                    Accessible.role: Accessible.Graphic
                    Accessible.name: Words.name
                    Shape {
                        width: 34
                        height: 34
                        scale: parent.width / 34
                        transformOrigin: Item.TopLeft
                        preferredRendererType: Shape.CurveRenderer
                        ShapePath {
                            fillColor: menuMark.ink
                            strokeColor: "transparent"
                            fillRule: ShapePath.OddEvenFill
                            PathSvg { path: Marks.menuCrescent }
                        }
                    }
                }
                CardLine {
                    objectName: "cardTitle"
                    visible: root.menu
                    unit: root.unit
                    boardLine: true
                    x: 48 * root.unit
                    y: 0
                    text: root.title
                    color: Kit.Tokens.textStrong
                    size: 34
                    weight: Font.DemiBold
                }
                CardLine {
                    objectName: "menuStatus"
                    visible: root.menu
                    unit: root.unit
                    boardLine: true
                    x: menuHeader.width - width
                    y: (menuHeader.height - height) / 2
                    text: Words.statusClock(root.battery, root.clockText)
                    color: ThemeInk.body
                    size: 22
                    weight: Font.Normal
                }
            }
            Column {
                id: standardHeader
                objectName: "cardHeader"
                visible: !root.menu
                x: 0
                y: 0
                width: section.width
                spacing: (root.pauseDrawer ? 6 : 8) * root.unit
                Item {
                    width: parent.width
                    height: breadcrumbLine.height
                    visible: !root.menu && root.breadcrumb.length > 0
                    CardLine {
                        id: breadcrumbLine
                        objectName: "cardBreadcrumb"
                        visible: !root.menu && root.breadcrumb.length > 0
                        unit: root.unit
                        boardLine: true
                        width: root.pauseDrawer ? parent.width - quickMenuPill.width - 12 * root.unit : parent.width
                        text: root.breadcrumb
                        capitalization: Font.AllUppercase
                        color: ThemeInk.rose
                        size: root.pauseDrawer ? 14 : 18
                        weight: Font.DemiBold
                        spacing: 0.22 * (root.pauseDrawer ? 14 : 18)
                    }
                    Rectangle {
                        id: quickMenuPill
                        objectName: "quickMenuTag"
                        visible: root.pauseDrawer && (root.drawerLabels?.quickMenuTag ?? "").length > 0
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        height: 26 * root.unit
                        width: quickMenuWords.width + 20 * root.unit
                        radius: 13 * root.unit
                        color: Qt.alpha(Kit.Tokens.accent, 0.16)
                        border.width: 1 * root.unit
                        border.color: Qt.alpha(Kit.Tokens.accent, 0.4)
                        CardLine {
                            id: quickMenuWords
                            unit: root.unit
                            boardLine: true
                            anchors.centerIn: parent
                            text: root.drawerLabels?.quickMenuTag ?? ""
                            color: Kit.Tokens.accent
                            size: 13
                            weight: Font.DemiBold
                        }
                    }
                }
                CardLine {
                    objectName: "cardTitle"
                    visible: !root.menu
                    unit: root.unit
                    boardLine: true
                    boardLineHeight: root.pauseDrawer ? 38 : 53
                    width: parent.width
                    text: root.title
                    color: Kit.Tokens.textStrong
                    size: root.pauseDrawer ? 34 : 50
                    weight: Font.DemiBold
                    spacing: -0.01 * (root.pauseDrawer ? 34 : 50)
                    wrapMode: Text.WordWrap
                    lineHeight: root.pauseDrawer ? 38 : 53
                    lineHeightMode: Text.FixedHeight
                }
                CardLine {
                    objectName: "cardSubtitle"
                    visible: !root.menu && root.subtitle.length > 0
                    unit: root.unit
                    boardLine: true
                    boardLineHeight: 30.45
                    width: 520 * root.unit
                    text: root.subtitle
                    color: ThemeInk.body
                    size: 21
                    weight: Font.Light
                    wrapMode: Text.WordWrap
                    lineHeight: 30.45
                    lineHeightMode: Text.FixedHeight
                }
            }
            Column {
                id: quickStateStrip
                objectName: "quickStateStrip"
                visible: root.pauseDrawer && (root.quickStrip?.visible ?? false)
                x: 0
                y: standardHeader.height + 14 * root.unit
                width: section.width
                spacing: 8 * root.unit
                property int stripSlot: 0
                property int stripRow: 0
                Kit.Walkable {
                    id: quickStripControl
                    objectName: "quickStripFocus"
                    controller: root.controller
                    width: 0
                    height: 0
                    onActivated: {
                        const slots = root.quickStrip?.slots ?? []
                        const s = slots[quickStateStrip.stripSlot]
                        if (!s) return
                        if (quickStateStrip.stripRow === 0) root.quickSlotSaved(s.slot)
                        else if (s.exists) root.quickSlotLoaded(s.slot)
                    }
                    Keys.onLeftPressed: {
                        if (quickStateStrip.stripSlot > 0) {
                            quickStateStrip.stripSlot -= 1
                        } else {
                            root.quickStripStepped(-1)
                            const n = (root.quickStrip?.slots ?? []).length
                            quickStateStrip.stripSlot = n > 0 ? n - 1 : 0
                        }
                    }
                    Keys.onRightPressed: {
                        const n = (root.quickStrip?.slots ?? []).length
                        if (quickStateStrip.stripSlot + 1 < n) {
                            quickStateStrip.stripSlot += 1
                        } else {
                            quickStateStrip.stripSlot = 0
                            root.quickStripStepped(1)
                        }
                    }
                    Keys.onUpPressed: {
                        if (quickStateStrip.stripRow > 0) quickStateStrip.stripRow = 0
                    }
                    Keys.onDownPressed: {
                        if (quickStateStrip.stripRow === 0) {
                            quickStateStrip.stripRow = 1
                        } else {
                            list.focus = true
                            list.currentIndex = 0
                            list.forceActiveFocus()
                        }
                    }
                }
                Rectangle {
                    width: parent.width
                    height: 1 * root.unit
                    color: ThemeInk.hairline
                }
                Item {
                    width: parent.width
                    height: 26 * root.unit
                    CardLine {
                        objectName: "quickStripHeader"
                        unit: root.unit
                        boardLine: true
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        text: root.quickStrip?.header ?? ""
                        color: ThemeInk.body
                        size: 16
                        weight: Font.DemiBold
                        spacing: 0.14 * 16
                    }
                    Row {
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 6 * root.unit
                        Rectangle {
                            objectName: "quickStripPrev"
                            width: 26 * root.unit
                            height: 24 * root.unit
                            radius: 6 * root.unit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * root.unit
                            border.color: ThemeInk.hairline
                            CardChevron {
                                unit: root.unit
                                back: true
                                side: 14
                                ink: Kit.Tokens.textStrong
                                anchors.centerIn: parent
                            }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: root.quickStripStepped(-1)
                            }
                        }
                        CardLine {
                            objectName: "quickStripRange"
                            unit: root.unit
                            boardLine: true
                            anchors.verticalCenter: parent.verticalCenter
                            text: root.quickStrip?.rangeLabel ?? ""
                            color: Kit.Tokens.muted
                            size: 16
                            weight: Font.DemiBold
                        }
                        Rectangle {
                            objectName: "quickStripNext"
                            width: 26 * root.unit
                            height: 24 * root.unit
                            radius: 6 * root.unit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * root.unit
                            border.color: ThemeInk.hairline
                            CardChevron {
                                unit: root.unit
                                side: 14
                                ink: Kit.Tokens.textStrong
                                anchors.centerIn: parent
                            }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: root.quickStripStepped(1)
                            }
                        }
                    }
                }
                Row {
                    width: parent.width
                    height: 122 * root.unit
                    spacing: 10 * root.unit
                    Repeater {
                        model: root.quickStrip ? root.quickStrip.slots : null
                        Rectangle {
                            id: qSlot
                            required property int index
                            required property var modelData
                            objectName: "quickSlot." + qSlot.modelData.slot
                            width: (quickStateStrip.width - 20 * root.unit) / 3
                            height: 122 * root.unit
                            radius: 12 * root.unit
                            color: Kit.Tokens.inputSurface
                            border.width: (qSlot.modelData.selected ? 2 : 1) * root.unit
                            border.color: qSlot.modelData.selected ? Kit.Tokens.accent : ThemeInk.hairline
                            Rectangle {
                                id: qThumb
                                x: 6 * root.unit
                                y: 4 * root.unit
                                width: parent.width - 12 * root.unit
                                height: 42 * root.unit
                                radius: 8 * root.unit
                                color: Kit.Tokens.surface
                                clip: true
                                Image {
                                    anchors.fill: parent
                                    visible: qSlot.modelData.exists && qSlot.modelData.picture.length > 0
                                    source: qSlot.modelData.picture
                                    fillMode: Image.PreserveAspectCrop
                                    asynchronous: true
                                }
                                CardLine {
                                    visible: !qSlot.modelData.exists || qSlot.modelData.picture.length === 0
                                    unit: root.unit
                                    boardLine: true
                                    anchors.centerIn: parent
                                    text: qSlot.modelData.label
                                    color: Kit.Tokens.muted
                                    size: 18
                                }
                            }
                            CardLine {
                                x: 8 * root.unit
                                y: 48 * root.unit
                                width: parent.width - 16 * root.unit
                                unit: root.unit
                                boardLine: true
                                text: qSlot.modelData.label
                                color: Kit.Tokens.textStrong
                                size: 18
                                weight: Font.DemiBold
                                elide: Text.ElideRight
                            }
                            CardLine {
                                x: 8 * root.unit
                                y: 70 * root.unit
                                width: parent.width - 16 * root.unit
                                unit: root.unit
                                boardLine: true
                                text: qSlot.modelData.when
                                color: Kit.Tokens.muted
                                size: 16
                                elide: Text.ElideRight
                            }
                            Row {
                                x: 6 * root.unit
                                y: 94 * root.unit
                                width: parent.width - 12 * root.unit
                                height: 22 * root.unit
                                spacing: 4 * root.unit
                                Rectangle {
                                    objectName: "quickSlotSave." + qSlot.modelData.slot
                                    width: (parent.width - 4 * root.unit) / 2
                                    height: parent.height
                                    radius: 6 * root.unit
                                    color: Qt.alpha(Kit.Tokens.accent, 0.22)
                                    border.width: (quickStripControl.activeFocus && quickStateStrip.stripSlot === qSlot.index && quickStateStrip.stripRow === 0 ? 2 : 0) * root.unit
                                    border.color: Kit.Tokens.accent
                                    CardLine {
                                        unit: root.unit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.quickStrip?.saveLabel ?? ""
                                        color: Kit.Tokens.textStrong
                                        size: 16
                                        weight: Font.DemiBold
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: root.quickSlotSaved(qSlot.modelData.slot)
                                    }
                                }
                                Rectangle {
                                    objectName: "quickSlotLoad." + qSlot.modelData.slot
                                    width: (parent.width - 4 * root.unit) / 2
                                    height: parent.height
                                    radius: 6 * root.unit
                                    opacity: qSlot.modelData.exists ? 1.0 : 0.4
                                    color: ThemeInk.rowSurface
                                    border.width: (quickStripControl.activeFocus && quickStateStrip.stripSlot === qSlot.index && quickStateStrip.stripRow === 1 ? 2 : 0) * root.unit
                                    border.color: Kit.Tokens.accent
                                    CardLine {
                                        unit: root.unit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: root.quickStrip?.loadLabel ?? ""
                                        color: Kit.Tokens.textStrong
                                        size: 16
                                        weight: Font.DemiBold
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        enabled: qSlot.modelData.exists
                                        onClicked: root.quickSlotLoaded(qSlot.modelData.slot)
                                    }
                                }
                            }
                        }
                    }
                }
                Rectangle {
                    width: parent.width
                    height: 1 * root.unit
                    color: ThemeInk.hairline
                }
            }
            Item {
                id: rowsArea
                objectName: "AdaptiveCardRows"
                x: 0
                y: root.pauseDrawer ? (quickStateStrip.visible ? quickStateStrip.y + quickStateStrip.height + 10 * root.unit : standardHeader.height + 20 * root.unit) : (root.menu ? menuHeader.height + 34 * root.unit : standardHeader.height + 26 * root.unit)
                width: section.width
                height: section.height - y - (root.pauseDrawer ? 34 * root.unit : (root.menu ? 56 * root.unit : 0))
                ListView {
                    id: list
                    objectName: "PadMenuList"
                    anchors.fill: parent
                    model: root.rows
                    focus: true
                    interactive: false
                    cacheBuffer: 0
                    clip: list.contentHeight > list.height
                    spacing: (root.pauseDrawer ? 4 : 6) * root.unit
                    keyNavigationEnabled: true
                    keyNavigationWraps: false
                    highlightMoveDuration: Kit.Tokens.instant
                    highlightResizeDuration: Kit.Tokens.instant
                    Accessible.role: Accessible.List
                    onCurrentIndexChanged: if (list.currentIndex !== root.current) root.focused(list.currentIndex)
                    delegate: MenuRowEclipse {
                        id: row
                        required property int index
                        required property var model
                        objectName: "cardRow." + row.index
                        width: ListView.view.width
                        unit: root.unit
                        pixelScale: root.pixelScale
                        rowIndex: row.index
                        padFamily: root.padFamily
                        controller: root.controller
                        menu: root.menu
                        compactDrawer: root.pauseDrawer
                        continueCard: root.menu && root.hasContinue && row.index === 0
                        continueTitle: root.continueTitle
                        continueSubtitle: root.continueSubtitle
                        continuePicture: root.continuePicture
                        label: row.model.label
                        value: row.model.value
                        icon: row.model.icon ?? ""
                        steps: row.model.steps ?? false
                        opens: row.model.opens ?? false
                        dimmed: row.model.dimmed ?? false
                        sectionEnd: row.model.sectionEnd ?? false
                        current: ListView.isCurrentItem
                        focus: ListView.isCurrentItem
                        onActivated: root.chosen(row.index)
                        onActiveFocusChanged: list.currentIndex = row.activeFocus ? row.index : list.currentIndex
                        Keys.onUpPressed: (event) => {
                            if (root.pauseDrawer && quickStateStrip.visible && row.index === 0) {
                                quickStateStrip.stripRow = 0
                                quickStripControl.forceActiveFocus()
                                event.accepted = true
                            } else {
                                event.accepted = false
                            }
                        }
                        Keys.onLeftPressed: (event) => root.stepped(row.index, -1, event.isAutoRepeat)
                        Keys.onRightPressed: (event) => root.stepped(row.index, 1, event.isAutoRepeat)
                        Keys.onPressed: (event) => root.keyed(event.key)
                    }
                }
            }
            CardLine {
                objectName: "cardFooter"
                visible: root.footer.length > 0
                unit: root.unit
                boardLine: true
                x: 0
                y: rowsArea.y + list.contentHeight + 20 * root.unit
                width: section.width
                text: root.footer
                color: Kit.Tokens.muted
                size: 19
                wrapMode: Text.WordWrap
            }
            Kit.HelpBar {
                id: menuHelp
                objectName: "cardHelp"
                visible: root.menu
                x: 0
                y: section.height - height
                controller: root.controller
                model: root.help
                family: root.padFamily
                fitted: true
                ruled: false
                color: "transparent"
                labelColor: ThemeInk.body
                iconColor: Kit.Tokens.muted
                leadStyle: Kit.GlyphStyles.Filled
                leadColor: Kit.Tokens.accent
                entrySpacing: 34 * root.unit
                glyphGap: 10 * root.unit
                glyphSize: 34 * root.unit
                snapped: false
                label: Component {
                    CardLine {
                        objectName: "helpWords-" + text
                        unit: root.unit
                        boardLine: true
                        size: 21
                    }
                }
                glyph: Component {
                    CardGlyph {
                        unit: root.unit
                        side: 34
                        ink: ThemeInk.body
                    }
                }
            }
            Item {
                id: drawerFooter
                objectName: "pauseDrawerFooter"
                visible: root.pauseDrawer
                x: 0
                y: section.height - 26 * root.unit
                width: section.width
                height: 26 * root.unit
                Rectangle {
                    x: 0
                    y: 0
                    width: parent.width
                    height: 1 * root.unit
                    color: ThemeInk.hairline
                }
                CardLine {
                    unit: root.unit
                    boardLine: true
                    anchors.left: parent.left
                    anchors.bottom: parent.bottom
                    text: root.drawerLabels?.closeHint ?? ""
                    color: Kit.Tokens.muted
                    size: 13
                }
                CardLine {
                    unit: root.unit
                    boardLine: true
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    text: root.drawerLabels?.autoSaveLabel ?? ""
                    color: Kit.Tokens.success
                    size: 13
                }
            }
        }
    }
    Rectangle {
        id: detailCard
        objectName: "AdaptiveCardPane"
        visible: root.paneShown
        opacity: 1 - root.slide
        x: (root.pauseDrawer ? 612 : 800) * root.unit
        y: 210 * root.unit
        width: 760 * root.unit
        height: root.paneDrawn && root.paneHeight > 0 ? root.paneHeight + 72 * root.unit : detailColumn.implicitHeight + 72 * root.unit
        radius: 28 * root.unit
        color: Qt.alpha(Kit.Tokens.surface, 0.95)
        border.width: 1 * root.unit
        border.color: ThemeInk.hairline
        Column {
            id: detailColumn
            objectName: "AdaptiveDetail"
            visible: !root.paneDrawn
            x: 36 * root.unit
            y: 36 * root.unit
            width: detailCard.width - 72 * root.unit
            spacing: 22 * root.unit
            Item {
                id: coreRow
                objectName: "paneCoreRow"
                visible: root.paneCore.length > 0
                width: parent.width
                height: 25 * root.unit
                CardPlanet {
                    objectName: "panePlanet"
                    unit: root.unit
                    planet: root.panePlanet
                    side: 22
                    glowBlur: 10
                    glowSpread: 2
                    glowAlpha: 0.55
                    pixelScale: root.pixelScale
                    x: 0
                    y: (coreRow.height - height) / 2
                }
                CardLine {
                    objectName: "paneCoreName"
                    unit: root.unit
                    boardLine: true
                    x: 34 * root.unit
                    y: (coreRow.height - height) / 2
                    text: root.paneCore
                    color: ThemeInk.body
                    size: 20
                    weight: Font.Normal
                }
            }
            Image {
                objectName: "PanePicture"
                width: parent.width
                height: 444 * root.unit
                visible: root.panePicture.length > 0
                source: root.panePicture
                fillMode: Image.PreserveAspectFit
                asynchronous: true
            }
            CardLine {
                objectName: "PaneCaption"
                width: parent.width
                visible: root.paneCaption.length > 0
                unit: root.unit
                boardLine: true
                text: root.paneCaption
                color: Kit.Tokens.muted
                size: 19
                elide: Text.ElideRight
            }
            Repeater {
                model: root.paneLines
                Column {
                    id: said
                    required property int index
                    required property string modelData
                    width: detailColumn.width
                    spacing: 22 * root.unit
                    CardLine {
                        objectName: "paneLead." + said.index
                        unit: root.unit
                        boardLine: true
                        boardLineHeight: 34.8
                        width: parent.width
                        visible: said.modelData.length > 0
                        text: said.modelData
                        color: Kit.Tokens.textStrong
                        size: 24
                        weight: Font.Normal
                        wrapMode: Text.WordWrap
                        lineHeight: 34.8
                        lineHeightMode: Text.FixedHeight
                    }
                    CardLine {
                        objectName: "paneMuted." + said.index
                        unit: root.unit
                        boardLine: true
                        boardLineHeight: 27.55
                        width: parent.width
                        visible: text.length > 0
                        text: root.paneMuted?.[said.index] ?? ""
                        color: Kit.Tokens.muted
                        size: 19
                        weight: Font.Normal
                        wrapMode: Text.WordWrap
                        lineHeight: 27.55
                        lineHeightMode: Text.FixedHeight
                    }
                }
            }
            CardLine {
                objectName: "paneStatus"
                visible: root.paneStatus.length > 0
                unit: root.unit
                boardLine: true
                width: parent.width
                text: root.paneStatus
                color: root.paneStatusOk ? Kit.Tokens.success : ThemeInk.rose
                size: 20
                weight: Font.Normal
                wrapMode: Text.WordWrap
            }
        }
        Item {
            id: paneArea
            anchors.fill: parent
        }
    }
    Rectangle {
        id: statusPill
        objectName: "cardStatus"
        visible: !root.menu && (root.clockText.length > 0 || root.battery >= 0)
        opacity: 1 - root.slide
        readonly property string chargeText: Words.percent(root.battery)
        y: 48 * root.unit
        height: 56 * root.unit
        width: statusClock.x + statusClock.width + 22 * root.unit
        x: root.width - 200 * root.unit - width
        radius: 28 * root.unit
        color: Qt.alpha(Kit.Tokens.surface, 0.82)
        CardLine {
            id: statusBattery
            objectName: "cardBattery"
            visible: statusPill.chargeText.length > 0
            unit: root.unit
            boardLine: true
            x: 22 * root.unit
            y: (statusPill.height - height) / 2
            text: statusPill.chargeText
            color: Kit.Tokens.textStrong
            size: 22
            weight: Font.Normal
        }
        CardLine {
            id: statusClock
            objectName: "cardClock"
            unit: root.unit
            boardLine: true
            x: statusBattery.visible ? statusBattery.x + statusBattery.width + 22 * root.unit : 22 * root.unit
            y: (statusPill.height - height) / 2
            text: root.clockText
            color: Kit.Tokens.textStrong
            size: 22
            weight: Font.DemiBold
        }
    }
    Rectangle {
        id: badgePill
        objectName: "cardBadge"
        visible: !root.menu && root.badge.length > 0
        opacity: 1 - root.slide
        y: root.height - 120 * root.unit - height
        height: 46 * root.unit
        width: badgeText.width + 40 * root.unit
        x: root.width - 200 * root.unit - width
        radius: 23 * root.unit
        color: Qt.alpha(Kit.Tokens.surface, 0.86)
        CardLine {
            id: badgeText
            objectName: "cardBadgeWords"
            unit: root.unit
            boardLine: true
            x: 20 * root.unit
            y: (badgePill.height - height) / 2
            text: root.badge
            color: Kit.Tokens.textStrong
            size: 20
            weight: Font.Normal
        }
    }
    Rectangle {
        id: footerBar
        objectName: "cardFooterBar"
        visible: !root.menu
        x: 0
        y: root.height - height + height * root.slide
        width: root.width
        height: 76 * root.unit
        color: Kit.Tokens.surface
        Rectangle {
            objectName: "cardFooterRule"
            x: 0
            y: 0
            width: parent.width
            height: 2 * root.unit
            color: Kit.Tokens.rule
        }
        Kit.HelpBar {
            id: barHelp
            objectName: "cardHelp"
            visible: !root.menu
            x: 72 * root.unit
            y: (footerBar.height - height) / 2
            controller: root.controller
            model: root.help
            family: root.padFamily
            fitted: true
            ruled: false
            color: "transparent"
            labelColor: ThemeInk.body
            iconColor: Kit.Tokens.muted
            leadStyle: Kit.GlyphStyles.Filled
            leadColor: Kit.Tokens.accent
            entrySpacing: 34 * root.unit
            glyphGap: 10 * root.unit
            glyphSize: 34 * root.unit
            snapped: false
            label: Component {
                CardLine {
                    objectName: "helpWords-" + text
                    unit: root.unit
                    boardLine: true
                    size: 21
                }
            }
            glyph: Component {
                CardGlyph {
                    unit: root.unit
                    side: 34
                    ink: ThemeInk.body
                    keyPairs: true
                    boxMenu: true
                }
            }
        }
        CardLine {
            objectName: "cardPosition"
            visible: !root.menu && root.positionLine.length > 0
            unit: root.unit
            boardLine: true
            x: footerBar.width - 72 * root.unit - width
            y: (footerBar.height - height) / 2
            text: root.positionLine
            color: Kit.Tokens.muted
            size: 21
            weight: Font.Normal
        }
    }
}
