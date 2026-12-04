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
    readonly property alias paneSlot: paneArea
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
            const it = pauseRootRep.itemAt(root.current)
            if (it && root.visible && root.open && !quickStripControl.activeFocus) it.forceActiveFocus()
        } else {
            if (list.currentIndex !== root.current) list.currentIndex = root.current
            if (root.current >= 0 && root.current < list.count) list.positionViewAtIndex(root.current, ListView.Contain)
            if (slotGrid.currentIndex !== root.current) slotGrid.currentIndex = root.current
        }
    }
    onQuickStripChanged: {
        const n = (root.quickStrip?.slots ?? []).length
        if (n > 0 && quickStateStrip.stripSlot >= n) quickStateStrip.stripSlot = n - 1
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
                const it = pauseRootRep.itemAt(root.current)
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
            const paneH = root.paneShown ? (Math.min(180, (root.paneDrawn && root.paneHeight > 0 ? root.paneHeight : detailColumn.implicitHeight) / root.unit + 28) + 16) : 0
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
                    FocusScope {
                        id: pauseRootArea
                        objectName: "pauseRootLayout"
                        visible: root.isPauseRoot
                        anchors.fill: parent
                        focus: root.isPauseRoot
                        Column {
                            id: quickStateStrip
                            objectName: "quickStateStrip"
                            visible: root.isPauseRoot && (root.quickStrip?.visible ?? false)
                            x: 0
                            y: 56 * root.unit
                            width: pauseRootArea.width
                            spacing: 6 * root.unit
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
                                    if (quickStateStrip.stripRow > 0) {
                                        quickStateStrip.stripRow = 0
                                    } else {
                                        root.focused(0)
                                        const first = pauseRootRep.itemAt(0)
                                        if (first) first.forceActiveFocus()
                                    }
                                }
                                Keys.onDownPressed: {
                                    if (quickStateStrip.stripRow === 0) {
                                        quickStateStrip.stripRow = 1
                                    } else {
                                        root.focused(1)
                                        const second = pauseRootRep.itemAt(1)
                                        if (second) second.forceActiveFocus()
                                    }
                                }
                            }
                            Rectangle {
                                width: parent.width
                                height: 122 * root.unit
                                radius: 14 * root.unit
                                color: Kit.Tokens.inputSurface
                                border.width: 1 * root.unit
                                border.color: ThemeInk.hairline
                                Column {
                                    anchors.fill: parent
                                    anchors.margins: 8 * root.unit
                                    spacing: 6 * root.unit
                                    Item {
                                        width: parent.width
                                        height: 22 * root.unit
                                        CardLine {
                                            objectName: "quickStripHeader"
                                            unit: root.unit
                                            boardLine: true
                                            anchors.left: parent.left
                                            anchors.verticalCenter: parent.verticalCenter
                                            text: root.quickStrip?.header ?? ""
                                            color: Kit.Tokens.textStrong
                                            size: 13
                                            weight: Font.DemiBold
                                        }
                                        Row {
                                            anchors.right: parent.right
                                            anchors.verticalCenter: parent.verticalCenter
                                            spacing: 6 * root.unit
                                            Rectangle {
                                                objectName: "quickStripPrev"
                                                width: 22 * root.unit
                                                height: 20 * root.unit
                                                radius: 10 * root.unit
                                                color: Kit.Tokens.surface
                                                border.width: 1 * root.unit
                                                border.color: ThemeInk.hairline
                                                CardChevron {
                                                    unit: root.unit
                                                    back: true
                                                    side: 11
                                                    ink: Kit.Tokens.textStrong
                                                    anchors.centerIn: parent
                                                }
                                                MouseArea {
                                                    anchors.fill: parent
                                                    onClicked: root.quickStripStepped(-1)
                                                }
                                            }
                                            Rectangle {
                                                objectName: "quickStripNext"
                                                width: 22 * root.unit
                                                height: 20 * root.unit
                                                radius: 10 * root.unit
                                                color: Kit.Tokens.surface
                                                border.width: 1 * root.unit
                                                border.color: ThemeInk.hairline
                                                CardChevron {
                                                    unit: root.unit
                                                    side: 11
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
                                        height: 78 * root.unit
                                        spacing: 6 * root.unit
                                        Repeater {
                                            model: root.quickStrip ? root.quickStrip.slots : null
                                            Rectangle {
                                                id: qSlot
                                                required property int index
                                                required property var modelData
                                                objectName: "quickSlot." + qSlot.modelData.slot
                                                width: (parent.width - 12 * root.unit) / 3
                                                height: 78 * root.unit
                                                radius: 8 * root.unit
                                                color: Kit.Tokens.inputSurface
                                                border.width: (qSlot.modelData.selected ? 2 : 1) * root.unit
                                                border.color: qSlot.modelData.selected ? Kit.Tokens.accent : ThemeInk.hairline
                                                Rectangle {
                                                    x: 5 * root.unit
                                                    y: 4 * root.unit
                                                    width: parent.width - 10 * root.unit
                                                    height: 44 * root.unit
                                                    radius: 6 * root.unit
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
                                                        size: 12
                                                    }
                                                }
                                                Row {
                                                    x: 5 * root.unit
                                                    y: 52 * root.unit
                                                    width: parent.width - 10 * root.unit
                                                    height: 20 * root.unit
                                                    spacing: 4 * root.unit
                                                    Rectangle {
                                                        objectName: "quickSlotSave." + qSlot.modelData.slot
                                                        width: (parent.width - 4 * root.unit) / 2
                                                        height: parent.height
                                                        radius: 5 * root.unit
                                                        color: Qt.alpha(Kit.Tokens.accent, 0.22)
                                                        border.width: (quickStripControl.activeFocus && quickStateStrip.stripSlot === qSlot.index && quickStateStrip.stripRow === 0 ? 2 : 0) * root.unit
                                                        border.color: Kit.Tokens.accent
                                                        CardLine {
                                                            unit: root.unit
                                                            boardLine: true
                                                            anchors.centerIn: parent
                                                            text: root.quickStrip?.saveLabel ?? ""
                                                            color: Kit.Tokens.textStrong
                                                            size: 11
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
                                                        radius: 5 * root.unit
                                                        opacity: qSlot.modelData.exists ? 1.0 : 0.4
                                                        color: qSlot.modelData.exists ? Kit.Tokens.accent : ThemeInk.rowSurface
                                                        border.width: (quickStripControl.activeFocus && quickStateStrip.stripSlot === qSlot.index && quickStateStrip.stripRow === 1 ? 2 : 0) * root.unit
                                                        border.color: Kit.Tokens.accent
                                                        CardLine {
                                                            unit: root.unit
                                                            boardLine: true
                                                            anchors.centerIn: parent
                                                            text: root.quickStrip?.loadLabel ?? ""
                                                            color: qSlot.modelData.exists ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                                            size: 11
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
                                }
                            }
                        }
                        Repeater {
                            id: pauseRootRep
                            model: root.isPauseRoot ? root.rows : null
                            onCountChanged: if (root.isPauseRoot && root.visible && root.open) focusTimer.restart()
                            delegate: MenuRowEclipse {
                                id: pRow
                                required property int index
                                required property var model
                                objectName: "cardRow." + pRow.index
                                x: pRow.index === 2 ? (pauseRootArea.width + 8 * root.unit) / 2 : 0
                                y: pRow.index === 0
                                    ? 0
                                    : (pRow.index === 1 || pRow.index === 2
                                        ? quickStateStrip.y + quickStateStrip.height + 8 * root.unit
                                        : quickStateStrip.y + quickStateStrip.height + 58 * root.unit + (pRow.index - 3) * 58 * root.unit)
                                width: (pRow.index === 1 || pRow.index === 2) ? (pauseRootArea.width - 8 * root.unit) / 2 : pauseRootArea.width
                                unit: root.unit
                                pixelScale: root.pixelScale
                                rowIndex: pRow.index
                                padFamily: root.padFamily
                                controller: root.controller
                                menu: false
                                compactDrawer: true
                                continueCard: false
                                label: pRow.model.label
                                value: pRow.model.value
                                icon: pRow.model.icon ?? ""
                                steps: pRow.model.steps ?? false
                                opens: pRow.model.opens ?? false
                                dimmed: pRow.model.dimmed ?? false
                                sectionEnd: false
                                rowMeta: root.drawerLabels?.rowMeta?.[pRow.index] ?? null
                                current: root.current === pRow.index
                                focus: root.isPauseRoot && root.current === pRow.index
                                onActivated: root.chosen(pRow.index)
                                onActiveFocusChanged: if (pRow.activeFocus && root.isPauseRoot && root.current !== pRow.index) root.focused(pRow.index)
                                Keys.onUpPressed: (event) => {
                                    if (pRow.index > 0) {
                                        root.focused(pRow.index - 1)
                                        const prev = pauseRootRep.itemAt(pRow.index - 1)
                                        if (prev) prev.forceActiveFocus()
                                    }
                                    event.accepted = true
                                }
                                Keys.onDownPressed: (event) => {
                                    if (pRow.index + 1 < pauseRootRep.count) {
                                        root.focused(pRow.index + 1)
                                        const next = pauseRootRep.itemAt(pRow.index + 1)
                                        if (next) next.forceActiveFocus()
                                    }
                                    event.accepted = true
                                }
                                Keys.onLeftPressed: (event) => root.stepped(pRow.index, -1, event.isAutoRepeat)
                                Keys.onRightPressed: (event) => root.stepped(pRow.index, 1, event.isAutoRepeat)
                                Keys.onPressed: (event) => root.keyed(event.key)
                            }
                        }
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
                    GridView {
                        id: slotGrid
                        objectName: "pauseSlotGrid"
                        visible: root.isSlotGridPage
                        anchors.fill: parent
                        focus: root.isSlotGridPage
                        clip: true
                        cellWidth: Math.floor(width / 2)
                        cellHeight: 152 * root.unit
                        model: root.drawerLabels?.slotsGrid ?? []
                        keyNavigationEnabled: true
                        keyNavigationWraps: false
                        highlightMoveDuration: Kit.Tokens.instant
                        onCurrentIndexChanged: if (root.isSlotGridPage && slotGrid.activeFocus && slotGrid.currentIndex !== root.current) root.focused(slotGrid.currentIndex)
                        delegate: Kit.Walkable {
                            id: sCard
                            required property int index
                            required property var modelData
                            objectName: "pauseSlotCard." + (sCard.index + 1)
                            controller: root.controller
                            width: slotGrid.cellWidth - 10 * root.unit
                            height: slotGrid.cellHeight - 10 * root.unit
                            focus: GridView.isCurrentItem
                            readonly property bool active: GridView.isCurrentItem
                            onActivated: root.chosen(sCard.index)
                            onActiveFocusChanged: if (activeFocus) slotGrid.currentIndex = sCard.index
                            Rectangle {
                                anchors.fill: parent
                                radius: 14 * root.unit
                                opacity: (sCard.modelData.disabled ?? false) ? 0.52 : 1.0
                                color: sCard.active ? Qt.alpha(Kit.Tokens.accent, 0.16) : Kit.Tokens.inputSurface
                                border.width: (sCard.active ? 2 : 1) * root.unit
                                border.color: sCard.active ? Kit.Tokens.accent : ThemeInk.hairline
                                Column {
                                    anchors.fill: parent
                                    anchors.margins: 8 * root.unit
                                    spacing: 6 * root.unit
                                    Rectangle {
                                        width: parent.width
                                        height: 92 * root.unit
                                        radius: 8 * root.unit
                                        color: Kit.Tokens.surface
                                        border.width: (sCard.modelData.exists ? 0 : 1) * root.unit
                                        border.color: ThemeInk.hairline
                                        clip: true
                                        Image {
                                            anchors.fill: parent
                                            visible: (sCard.modelData.exists ?? false) && (sCard.modelData.picture ?? "").length > 0
                                            source: sCard.modelData.picture ?? ""
                                            fillMode: Image.PreserveAspectCrop
                                            asynchronous: true
                                        }
                                        CardLine {
                                            visible: !(sCard.modelData.exists ?? false) || (sCard.modelData.picture ?? "").length === 0
                                            unit: root.unit
                                            boardLine: true
                                            anchors.centerIn: parent
                                            text: sCard.modelData.emptyText ?? ""
                                            color: Kit.Tokens.muted
                                            size: 13
                                        }
                                    }
                                    Item {
                                        width: parent.width
                                        height: 22 * root.unit
                                        CardLine {
                                            unit: root.unit
                                            boardLine: true
                                            anchors.left: parent.left
                                            anchors.verticalCenter: parent.verticalCenter
                                            text: sCard.modelData.label ?? ""
                                            color: sCard.active ? Kit.Tokens.accent : Kit.Tokens.textStrong
                                            size: 14
                                            weight: Font.DemiBold
                                        }
                                        CardLine {
                                            unit: root.unit
                                            boardLine: true
                                            anchors.right: parent.right
                                            anchors.verticalCenter: parent.verticalCenter
                                            text: sCard.modelData.when ?? ""
                                            color: Kit.Tokens.muted
                                            size: 12
                                            elide: Text.ElideRight
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                Rectangle {
                    id: ctrlOverlayCard
                    objectName: "pauseControllerOverlay"
                    visible: root.isCtrlPage
                    x: 0
                    y: section.height - 266 * root.unit
                    width: section.width
                    height: 226 * root.unit
                    radius: 14 * root.unit
                    color: Kit.Tokens.inputSurface
                    border.width: 1 * root.unit
                    border.color: ThemeInk.hairline
                    CardLine {
                        unit: root.unit
                        boardLine: true
                        x: 14 * root.unit
                        y: 12 * root.unit
                        text: root.drawerLabels?.ctrlOverlayTitle ?? ""
                        color: Kit.Tokens.muted
                        size: 12
                        weight: Font.Bold
                        spacing: 1.1
                    }
                    Item {
                        anchors.horizontalCenter: parent.horizontalCenter
                        y: 42 * root.unit
                        width: 320 * root.unit
                        height: 168 * root.unit
                        Shape {
                            width: 320
                            height: 168
                            scale: root.unit
                            transformOrigin: Item.TopLeft
                            preferredRendererType: Shape.CurveRenderer
                            ShapePath {
                                fillColor: Qt.alpha(Kit.Tokens.surface, 0.55)
                                strokeColor: ThemeInk.hairline
                                strokeWidth: 1.6
                                PathSvg { path: root.drawerLabels?.ctrlSilhouettePath ?? "" }
                            }
                        }
                        Rectangle {
                            x: 64 * root.unit; y: 66 * root.unit; width: 42 * root.unit; height: 14 * root.unit; radius: 4 * root.unit
                            color: Qt.alpha(Kit.Tokens.textStrong, 0.22); border.width: 1 * root.unit; border.color: ThemeInk.hairline
                        }
                        Rectangle {
                            x: 78 * root.unit; y: 52 * root.unit; width: 14 * root.unit; height: 42 * root.unit; radius: 4 * root.unit
                            color: Qt.alpha(Kit.Tokens.textStrong, 0.22); border.width: 1 * root.unit; border.color: ThemeInk.hairline
                        }
                        Repeater {
                            model: root.drawerLabels?.ctrlButtons ?? []
                            Rectangle {
                                id: ctrlBtn
                                required property var modelData
                                x: (ctrlBtn.modelData.x ?? 0) * root.unit
                                y: (ctrlBtn.modelData.y ?? 0) * root.unit
                                width: 22 * root.unit
                                height: 22 * root.unit
                                radius: 11 * root.unit
                                color: Kit.Tokens.surface
                                border.width: 1 * root.unit
                                border.color: Qt.alpha(Kit.Tokens.accent, 0.5)
                                CardLine {
                                    unit: root.unit
                                    boardLine: true
                                    anchors.centerIn: parent
                                    text: ctrlBtn.modelData.lbl ?? ""
                                    color: Kit.Tokens.textStrong
                                    size: 10
                                    weight: Font.DemiBold
                                }
                            }
                        }
                    }
                }
                Rectangle {
                    id: detailCard
                    objectName: "AdaptiveCardPane"
                    visible: root.paneShown
                    x: 0
                    y: rowsArea.y + rowsArea.height + 10 * root.unit
                    width: section.width
                    height: root.paneShown ? Math.min(180 * root.unit, (root.paneDrawn && root.paneHeight > 0 ? root.paneHeight + 24 * root.unit : detailColumn.implicitHeight + 28 * root.unit)) : 0
                    radius: 14 * root.unit
                    color: Kit.Tokens.inputSurface
                    border.width: 1 * root.unit
                    border.color: ThemeInk.hairline
                    clip: true
                    Column {
                        id: detailColumn
                        objectName: "AdaptiveDetail"
                        visible: !root.paneDrawn
                        x: 16 * root.unit
                        y: 12 * root.unit
                        width: detailCard.width - 32 * root.unit
                        spacing: 8 * root.unit
                        Item {
                            id: coreRow
                            objectName: "paneCoreRow"
                            visible: root.paneCore.length > 0
                            width: parent.width
                            height: 22 * root.unit
                            CardPlanet {
                                objectName: "panePlanet"
                                unit: root.unit
                                planet: root.panePlanet
                                side: 18
                                glowBlur: 8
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
                                x: 28 * root.unit
                                y: (coreRow.height - height) / 2
                                text: root.paneCore
                                color: ThemeInk.body
                                size: 16
                                weight: Font.DemiBold
                            }
                        }
                        Repeater {
                            model: root.paneLines
                            Column {
                                id: said
                                required property int index
                                required property string modelData
                                width: detailColumn.width
                                spacing: 4 * root.unit
                                CardLine {
                                    objectName: "paneLead." + said.index
                                    unit: root.unit
                                    boardLine: true
                                    width: parent.width
                                    visible: said.modelData.length > 0
                                    text: said.modelData
                                    color: Kit.Tokens.textStrong
                                    size: 16
                                    weight: Font.Normal
                                    wrapMode: Text.WordWrap
                                }
                                CardLine {
                                    objectName: "paneMuted." + said.index
                                    unit: root.unit
                                    boardLine: true
                                    width: parent.width
                                    visible: text.length > 0
                                    text: root.paneMuted?.[said.index] ?? ""
                                    color: Kit.Tokens.muted
                                    size: 14
                                    weight: Font.Normal
                                    wrapMode: Text.WordWrap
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
                            size: 15
                            weight: Font.DemiBold
                            wrapMode: Text.WordWrap
                        }
                    }
                    Item {
                        id: paneArea
                        anchors.fill: parent
                    }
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
