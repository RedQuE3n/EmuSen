pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Shared Eclipse 2.0 drawer and centered modal card host: left Quick Menu and Pause Drawers (all subpages) and centered Library Options / Core modals.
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
    property bool open: true
    property bool menu: false
    property bool pauseDrawer: false
    property bool leftDrawer: false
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
    readonly property bool dockedLeft: root.pauseDrawer || root.leftDrawer
    readonly property bool isPauseRoot: root.pauseDrawer && (root.drawerLabels?.isPauseRoot ?? false)
    readonly property bool isDisplayPage: root.pauseDrawer && (root.drawerLabels?.isDisplayPage ?? false)
    readonly property bool isSlotGridPage: root.pauseDrawer && (root.drawerLabels?.isSlotGrid ?? false)
    readonly property bool isCtrlPage: root.pauseDrawer && (root.drawerLabels?.isControllers ?? false)
    readonly property bool paneShown: !root.pauseDrawer && !root.menu && ((root.paneLines?.length ?? 0) > 0 || root.paneCore.length > 0 || root.paneStatus.length > 0 || root.panePicture.length > 0 || root.paneCaption.length > 0 || root.paneDrawn)
    readonly property alias paneSlot: detailCard.paneSlot
    readonly property alias list: list
    signal chosen(int index)
    signal stepped(int index, int by, bool held)
    signal focused(int index)
    signal keyed(int key)
    signal quickStripStepped(int delta)
    signal quickSlotSaved(int slot)
    signal quickSlotLoaded(int slot)
    onCurrentChanged: {
        if (root.isPauseRoot) {
            const it = pauseRootArea.pauseRootRep.itemAt(root.current)
            if (it && root.visible && root.open && !pauseRootArea.quickStripControl.activeFocus) it.forceActiveFocus()
        } else {
            if (list.currentIndex !== root.current) list.currentIndex = root.current
            if (root.current >= 0 && root.current < list.count) list.positionViewAtIndex(root.current, ListView.Contain)
            if (slotGrid.currentIndex !== root.current) slotGrid.currentIndex = root.current
        }
    }
    onQuickStripChanged: {
        const n = (root.quickStrip?.slots ?? []).length
        if (n > 0 && pauseRootArea.quickStateStrip.stripSlot >= n) pauseRootArea.quickStateStrip.stripSlot = n - 1
    }
    Timer {
        id: focusTimer
        interval: 0
        repeat: false
        onTriggered: {
            if (!root.visible || !root.open) return
            if (root.isSlotGridPage) {
                if (slotGrid.currentIndex !== root.current) slotGrid.currentIndex = root.current
                slotGrid.forceLayout()
                if (slotGrid.currentItem) slotGrid.currentItem.forceActiveFocus()
                else slotGrid.forceActiveFocus()
            } else if (root.isPauseRoot) {
                const it = pauseRootArea.pauseRootRep.itemAt(root.current)
                if (it) it.forceActiveFocus()
                else pauseRootArea.forceActiveFocus()
            } else {
                if (list.currentIndex !== root.current) list.currentIndex = root.current
                list.forceLayout()
                if (list.currentItem) list.currentItem.forceActiveFocus()
                else list.forceActiveFocus()
            }
        }
    }
    onOpenChanged: if (root.visible && root.open) focusTimer.restart()
    onVisibleChanged: if (root.visible && root.open) focusTimer.restart()
    onIsSlotGridPageChanged: if (root.visible && root.open) focusTimer.restart()
    onIsPauseRootChanged: if (root.visible && root.open) focusTimer.restart()
    onPauseDrawerChanged: if (!root.pauseDrawer && pauseRootArea.quickStripControl.activeFocus) {
        list.focus = true
        list.forceActiveFocus()
    }
    Rectangle {
        objectName: "AdaptiveCardScrim"
        anchors.fill: parent
        color: root.scrimColor
    }
    Item {
        id: cardHost
        x: root.dockedLeft ? -(580 * root.unit) * root.slide : 0
        opacity: root.dockedLeft ? 1 : (1 - root.slide)
        width: root.width
        height: root.height
        readonly property real modalWidth: (root.menu ? 700 : 660) * root.unit
        readonly property real modalMaxHeight: Math.min(1060 * root.unit, root.height - 64 * root.unit)
        readonly property real modalContentHeight: {
            const hdr = root.menu ? 68 : (standardHeader.height / root.unit + 8)
            const n = list.count
            const hasCont = root.menu && root.hasContinue && n > 0
            const rowH = hasCont ? (116 + Math.max(0, n - 1) * 58) : (n * 62)
            const listH = Math.min(760, Math.max(120, rowH + Math.max(0, n - 1) * 6 + 12))
            const paneH = root.paneShown ? (Math.min(180, (root.paneDrawn && root.paneHeight > 0 ? root.paneHeight : detailCard.detailImplicitHeight) / root.unit + 28) + 16) : 0
            const footH = (root.footer.length > 0 ? 34 : 0) + 46
            return Math.min(modalMaxHeight, (hdr + listH + paneH + footH + 64) * root.unit)
        }
        Kit.Glow {
            visible: !root.pauseDrawer
            anchors.fill: surfaceCard
            radius: surfaceCard.radius
            color: ThemeInk.shadowHeavy
            blur: 56 * root.unit
            offsetX: (root.leftDrawer ? 18 : 0) * root.unit
            offsetY: (root.leftDrawer ? 0 : 18) * root.unit
            pixelScale: root.pixelScale
        }
        Rectangle {
            id: surfaceCard
            objectName: "cardSurface"
            x: root.dockedLeft ? 28 * root.unit : (root.width - width) / 2
            y: root.dockedLeft ? 24 * root.unit : (root.height - height) / 2
            width: root.dockedLeft ? 540 * root.unit : cardHost.modalWidth
            height: root.dockedLeft ? root.height - 48 * root.unit : cardHost.modalContentHeight
            radius: 24 * root.unit
            color: Qt.alpha(Kit.Tokens.surface, 0.96)
            border.width: 1 * root.unit
            border.color: ThemeInk.hairline
            Item {
                objectName: "pauseDrawerBg"
                anchors.fill: parent
                visible: root.pauseDrawer
            }
            Item {
                objectName: "quickMenuDrawerBg"
                anchors.fill: parent
                visible: root.leftDrawer && !root.pauseDrawer
            }
            Item {
                objectName: "cardModal"
                anchors.fill: parent
                visible: !root.dockedLeft
            }
            Item {
                id: section
                objectName: "cardSection"
                anchors.fill: parent
                anchors.margins: (root.pauseDrawer ? 22 : (root.leftDrawer ? 24 : 28)) * root.unit
                Item {
                    id: menuHeader
                    objectName: "menuHeader"
                    visible: root.menu && !root.pauseDrawer
                    x: 0
                    y: 0
                    width: section.width
                    height: 64 * root.unit
                    Rectangle {
                        x: 0
                        y: 0
                        height: 24 * root.unit
                        width: qmBadge.width + 18 * root.unit
                        radius: 12 * root.unit
                        color: Qt.alpha(Kit.Tokens.accent, 0.16)
                        border.width: 1 * root.unit
                        border.color: Qt.alpha(Kit.Tokens.accent, 0.4)
                        CardLine {
                            id: qmBadge
                            unit: root.unit
                            boardLine: true
                            anchors.centerIn: parent
                            text: root.breadcrumb
                            color: Kit.Tokens.accent
                            size: 12
                            weight: Font.Bold
                            spacing: 1.4
                        }
                    }
                    CardLine {
                        objectName: "menuStatus"
                        visible: root.menu && !root.pauseDrawer
                        unit: root.unit
                        boardLine: true
                        anchors.right: parent.right
                        y: 2 * root.unit
                        text: Words.statusClock(root.battery, root.clockText)
                        color: ThemeInk.body
                        size: 15
                        weight: Font.Normal
                    }
                    Row {
                        x: 0
                        y: 30 * root.unit
                        spacing: 10 * root.unit
                        Item {
                            id: menuMark
                            objectName: "menuMark"
                            readonly property color ink: Kit.Tokens.accent
                            anchors.verticalCenter: parent.verticalCenter
                            width: 26 * root.unit
                            height: 26 * root.unit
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
                            visible: root.menu && !root.pauseDrawer
                            unit: root.unit
                            boardLine: true
                            anchors.verticalCenter: parent.verticalCenter
                            width: section.width - 36 * root.unit
                            elide: Text.ElideRight
                            text: root.title
                            color: Kit.Tokens.textStrong
                            size: 24
                            weight: Font.DemiBold
                        }
                    }
                }
                Column {
                    id: standardHeader
                    objectName: "cardHeader"
                    visible: root.pauseDrawer || !root.menu
                    x: 0
                    y: 0
                    width: section.width
                    spacing: 6 * root.unit
                    Item {
                        width: parent.width
                        height: Math.max(breadcrumbLine.height, quickMenuPill.height)
                        visible: root.breadcrumb.length > 0 || quickMenuPill.visible || backPill.visible
                        CardLine {
                            id: breadcrumbLine
                            objectName: "cardBreadcrumb"
                            visible: root.breadcrumb.length > 0
                            unit: root.unit
                            boardLine: true
                            anchors.left: parent.left
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - (backPill.visible ? backPill.width : (quickMenuPill.visible ? quickMenuPill.width : 0)) - 12 * root.unit
                            text: root.breadcrumb
                            capitalization: Font.AllUppercase
                            color: ThemeInk.rose
                            size: 13
                            weight: Font.DemiBold
                            spacing: 2.2
                            elide: Text.ElideRight
                        }
                        Rectangle {
                            id: quickMenuPill
                            objectName: "quickMenuTag"
                            visible: root.pauseDrawer && (root.isPauseRoot || root.isDisplayPage) && (root.drawerLabels?.quickMenuTag ?? "").length > 0
                            anchors.right: backPill.visible ? backPill.left : parent.right
                            anchors.rightMargin: backPill.visible ? 8 * root.unit : 0
                            anchors.verticalCenter: parent.verticalCenter
                            height: 26 * root.unit
                            width: quickMenuWords.width + 20 * root.unit
                            radius: 13 * root.unit
                            color: Qt.alpha(ThemeInk.rose, 0.16)
                            border.width: 1 * root.unit
                            border.color: Qt.alpha(ThemeInk.rose, 0.42)
                            CardLine {
                                id: quickMenuWords
                                objectName: "quickMenuWords"
                                unit: root.unit
                                boardLine: true
                                anchors.centerIn: parent
                                text: root.drawerLabels?.quickMenuTag ?? ""
                                color: ThemeInk.rose
                                size: 12
                                weight: Font.DemiBold
                            }
                        }
                        Rectangle {
                            id: backPill
                            objectName: "drawerBackPill"
                            visible: root.pauseDrawer && (root.drawerLabels?.backLabel ?? "").length > 0
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            height: 28 * root.unit
                            width: backWords.width + 22 * root.unit
                            radius: 14 * root.unit
                            color: Kit.Tokens.inputSurface
                            border.width: 1 * root.unit
                            border.color: ThemeInk.hairline
                            CardLine {
                                id: backWords
                                unit: root.unit
                                boardLine: true
                                anchors.centerIn: parent
                                text: root.drawerLabels?.backLabel ?? ""
                                color: Kit.Tokens.textStrong
                                size: 13
                                weight: Font.DemiBold
                            }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: root.controller.backDeclined()
                            }
                        }
                    }
                    CardLine {
                        objectName: "cardTitle"
                        visible: root.pauseDrawer || !root.menu
                        unit: root.unit
                        boardLine: true
                        boardLineHeight: 34
                        width: parent.width
                        text: root.title
                        color: Kit.Tokens.textStrong
                        size: 26
                        weight: Font.DemiBold
                        wrapMode: Text.WordWrap
                        lineHeight: 34
                        lineHeightMode: Text.FixedHeight
                    }
                    CardLine {
                        objectName: "cardSubtitle"
                        visible: (root.pauseDrawer || !root.menu) && root.subtitle.length > 0
                        unit: root.unit
                        boardLine: true
                        boardLineHeight: 24
                        width: parent.width
                        text: root.subtitle
                        color: ThemeInk.body
                        size: 16
                        weight: Font.Normal
                        wrapMode: Text.WordWrap
                        lineHeight: 24
                        lineHeightMode: Text.FixedHeight
                    }
                }
                Item {
                    id: rowsArea
                    objectName: "AdaptiveCardRows"
                    x: 0
                    y: root.pauseDrawer
                        ? standardHeader.height + 12 * root.unit
                        : (root.menu ? menuHeader.height + 16 * root.unit : standardHeader.height + 16 * root.unit)
                    width: section.width
                    height: Math.max(80 * root.unit, section.height - y
                        - (root.pauseDrawer ? (root.isCtrlPage ? 276 * root.unit : 36 * root.unit) : ((root.paneShown ? detailCard.height + 14 * root.unit : 0) + (root.footer.length > 0 ? 34 * root.unit : 0) + 42 * root.unit)))
                    MenuCardEclipsePauseRoot {
                        id: pauseRootArea
                        host: root
                        visible: root.isPauseRoot
                        anchors.fill: parent
                        focus: root.isPauseRoot
                        onRestartFocusRequested: focusTimer.restart()
                    }
                    ListView {
                        id: list
                        objectName: "PadMenuList"
                        visible: !root.isSlotGridPage && !root.isPauseRoot
                        anchors.fill: parent
                        model: root.isPauseRoot ? null : root.rows
                        focus: !root.isSlotGridPage && !root.isPauseRoot
                        interactive: false
                        cacheBuffer: 0
                        clip: list.contentHeight > list.height
                        spacing: 6 * root.unit
                        keyNavigationEnabled: true
                        keyNavigationWraps: false
                        highlightMoveDuration: Kit.Tokens.instant
                        highlightResizeDuration: Kit.Tokens.instant
                        Accessible.role: Accessible.List
                        onCurrentIndexChanged: if (!root.isSlotGridPage && !root.isPauseRoot && list.activeFocus && list.currentIndex !== root.current) root.focused(list.currentIndex)
                        onCountChanged: if (!root.isSlotGridPage && !root.isPauseRoot && root.visible && root.open) {
                            list.currentIndex = root.current
                            focusTimer.restart()
                        }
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
                            menu: root.menu && !root.pauseDrawer
                            compactDrawer: root.pauseDrawer
                            continueCard: root.menu && !root.pauseDrawer && root.hasContinue && row.index === 0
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
                            rowMeta: root.drawerLabels?.rowMeta?.[row.index] ?? null
                            current: ListView.isCurrentItem
                            focus: ListView.isCurrentItem
                            onActivated: root.chosen(row.index)
                            onActiveFocusChanged: if (row.activeFocus && list.visible) list.currentIndex = row.index
                            Keys.onLeftPressed: (event) => root.stepped(row.index, -1, event.isAutoRepeat)
                            Keys.onRightPressed: (event) => root.stepped(row.index, 1, event.isAutoRepeat)
                            Keys.onPressed: (event) => root.keyed(event.key)
                        }
                    }
                    Rectangle {
                        id: pauseOpenShadersBtn
                        objectName: "pauseOpenShadersBtn"
                        visible: root.isDisplayPage && (root.drawerLabels?.openShadersLabel ?? "").length > 0
                        x: 0
                        y: Math.min(rowsArea.height - height - 8 * root.unit, list.contentHeight + 14 * root.unit)
                        width: rowsArea.width
                        height: 44 * root.unit
                        radius: 22 * root.unit
                        color: Kit.Tokens.inputSurface
                        border.width: 1 * root.unit
                        border.color: ThemeInk.hairline
                        CardLine {
                            objectName: "pauseOpenShadersLabel"
                            unit: root.unit
                            boardLine: true
                            anchors.centerIn: parent
                            text: root.drawerLabels?.openShadersLabel ?? ""
                            color: Kit.Tokens.textStrong
                            size: 15
                            weight: Font.DemiBold
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.rows.openShaders()
                        }
                    }
                    MenuCardEclipseSlotGrid {
                        id: slotGrid
                        host: root
                        visible: root.isSlotGridPage
                        anchors.fill: parent
                        focus: root.isSlotGridPage
                    }
                }
                MenuCardEclipseControllerOverlay {
                    id: ctrlOverlayCard
                    host: root
                    visible: root.isCtrlPage
                    x: 0
                    y: section.height - 266 * root.unit
                    width: section.width
                    height: 226 * root.unit
                }
                MenuCardEclipseDetailPane {
                    id: detailCard
                    host: root
                    visible: root.paneShown
                    x: 0
                    y: rowsArea.y + rowsArea.height + 10 * root.unit
                    width: section.width
                    height: root.paneShown ? Math.min(180 * root.unit, (root.paneDrawn && root.paneHeight > 0 ? root.paneHeight + 24 * root.unit : detailCard.detailImplicitHeight + 28 * root.unit)) : 0
                }
                CardLine {
                    objectName: "cardFooter"
                    visible: !root.pauseDrawer && root.footer.length > 0
                    unit: root.unit
                    boardLine: true
                    x: 0
                    y: section.height - 64 * root.unit
                    width: section.width
                    text: root.footer
                    color: Kit.Tokens.muted
                    size: 15
                    wrapMode: Text.WordWrap
                }
                Item {
                    id: modalFooter
                    objectName: "cardFooterBar"
                    visible: !root.pauseDrawer
                    x: 0
                    y: section.height - 34 * root.unit
                    width: section.width
                    height: 34 * root.unit
                    Rectangle {
                        x: 0
                        y: 0
                        width: parent.width
                        height: 1 * root.unit
                        color: ThemeInk.hairline
                    }
                    Kit.HelpBar {
                        id: modalHelp
                        objectName: "cardHelp"
                        x: 0
                        y: 8 * root.unit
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
                        entrySpacing: (root.dockedLeft ? 18 : 24) * root.unit
                        glyphGap: 8 * root.unit
                        glyphSize: 24 * root.unit
                        snapped: false
                        label: Component {
                            CardLine {
                                objectName: "helpWords-" + text
                                unit: root.unit
                                boardLine: true
                                size: 16
                            }
                        }
                        glyph: Component {
                            CardGlyph {
                                unit: root.unit
                                side: 24
                                ink: ThemeInk.body
                            }
                        }
                    }
                    CardLine {
                        objectName: "cardPosition"
                        visible: !root.menu && root.positionLine.length > 0
                        unit: root.unit
                        boardLine: true
                        anchors.right: parent.right
                        y: 8 * root.unit
                        text: root.positionLine
                        color: Kit.Tokens.muted
                        size: 16
                        weight: Font.Normal
                    }
                }
                Item {
                    id: drawerFooter
                    objectName: "pauseDrawerFooter"
                    visible: root.pauseDrawer
                    x: 0
                    y: section.height - 28 * root.unit
                    width: section.width
                    height: 28 * root.unit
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
                        color: (root.drawerLabels?.pendingApply === true) ? Kit.Tokens.coronaColor : Kit.Tokens.success
                        size: 13
                    }
                }
            }
        }
    }
}
