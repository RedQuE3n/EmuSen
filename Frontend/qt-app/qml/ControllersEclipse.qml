pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Eclipse 2.0 3-column Controllers workspace: Players & Seats (1-8), Button & Key Mapping, Global Hotkeys, Input & Rumble Tester.
FocusScope {
    id: outer
    required property SettingsModel settings
    required property int padFamily
    property int battery: -1
    property string clockText: ""
    property bool inputs: true
    property real leftStickX: 0
    property real leftStickY: 0
    property real rightStickX: 0
    property real rightStickY: 0
    focus: true

    Kit.NormalizedCanvas {
        id: canvas
        objectName: "controllersEclipse"
        readonly property SettingsModel settings: outer.settings
        readonly property int padFamily: outer.padFamily
        readonly property int battery: outer.battery
        readonly property string clockText: outer.clockText
        readonly property bool inputs: outer.inputs
        readonly property real leftStickX: outer.leftStickX
        readonly property real leftStickY: outer.leftStickY
        readonly property real rightStickX: outer.rightStickX
        readonly property real rightStickY: outer.rightStickY

    readonly property var board: canvas.settings.padMeta ?? ({})
    readonly property var ui: canvas.board.ui ?? ({})
    readonly property int subIndex: canvas.board.subIndex ?? 1
    readonly property bool keysMode: canvas.board.keys === true
    readonly property bool fromCard: canvas.board.fromCard === true
    readonly property bool capturing: canvas.board.capturing === true
    readonly property bool wizardActive: canvas.board.wizard === true
    readonly property bool sideFocused: canvas.board.sideFocused === true
    readonly property var sideNavItems: canvas.board.sideNav ?? []
    readonly property var playersList: canvas.board.players ?? []
    readonly property var seatsList: canvas.board.playersSeats ?? []
    readonly property var kbSeatsList: canvas.board.kbSeats ?? []
    readonly property var profilesList: canvas.board.profiles ?? []
    readonly property var variantsList: canvas.board.variants ?? []
    readonly property var allConsoles: canvas.board.allConsoles ?? []
    readonly property var controlsList: canvas.board.controlsList ?? []
    readonly property var hotkeysList: canvas.board.hotkeysList ?? []
    readonly property var testerInfo: canvas.board.tester ?? ({})
    readonly property var testerButtons: canvas.board.testerButtons ?? []
    readonly property var rebindModal: canvas.board.rebindModal ?? ({})
    readonly property int focusIndex: canvas.settings.padFocus
    readonly property string consoleKey: canvas.board.consoleKey ?? ""
    readonly property real px: Kit.CanvasUnits.designHeight / 1200

    // Live analog stick vector oscilloscope with circular deadzone boundary ring and live vector dot.
    component StickScope: Rectangle {
        id: scope
        required property string title
        required property string coordsLine
        required property string deadzoneLine
        required property real stickX
        required property real stickY
        required property real deadzone
        required property bool activeAxis
        required property real px

        radius: 16 * scope.px
        color: ThemeInk.rowSurface
        border.width: 1 * scope.px
        border.color: ThemeInk.hairline

        Column {
            anchors.centerIn: parent
            spacing: 12 * scope.px

            CardLine {
                anchors.horizontalCenter: parent.horizontalCenter
                unit: scope.px
                boardLine: true
                text: scope.title
                size: 16
                weight: Font.DemiBold
                color: Kit.Tokens.text
            }

            Rectangle {
                id: dial
                anchors.horizontalCenter: parent.horizontalCenter
                width: 170 * scope.px
                height: 170 * scope.px
                radius: 85 * scope.px
                color: Kit.Tokens.surface
                border.width: 2 * scope.px
                border.color: ThemeInk.hairline

                Rectangle { anchors.centerIn: parent; width: parent.width - 12 * scope.px; height: 1 * scope.px; color: ThemeInk.hairline }
                Rectangle { anchors.centerIn: parent; width: 1 * scope.px; height: parent.height - 12 * scope.px; color: ThemeInk.hairline }

                // Deadzone ring.
                Rectangle {
                    anchors.centerIn: parent
                    width: Math.max(12 * scope.px, dial.width * Math.min(0.95, Math.max(0.05, scope.deadzone)))
                    height: width
                    radius: width / 2
                    color: Qt.alpha(ThemeInk.attention, 0.14)
                    border.width: 1.5 * scope.px
                    border.color: ThemeInk.attention
                }

                // Live vector dot.
                Rectangle {
                    width: 16 * scope.px
                    height: 16 * scope.px
                    radius: 8 * scope.px
                    color: scope.activeAxis ? ThemeInk.success : Kit.Tokens.accent
                    x: dial.width / 2 + Math.max(-1, Math.min(1, scope.stickX)) * (dial.width / 2 - 10 * scope.px) - width / 2
                    y: dial.height / 2 + Math.max(-1, Math.min(1, scope.stickY)) * (dial.height / 2 - 10 * scope.px) - height / 2
                }
            }

            CardLine {
                anchors.horizontalCenter: parent.horizontalCenter
                unit: scope.px
                boardLine: true
                text: scope.coordsLine
                size: 13
                family: Kit.Tokens.faceCode
                color: Kit.Tokens.muted
            }

            CardLine {
                anchors.horizontalCenter: parent.horizontalCenter
                unit: scope.px
                boardLine: true
                text: scope.deadzoneLine
                size: 12
                color: scope.activeAxis ? ThemeInk.success : ThemeInk.dim
            }
        }
    }

    // Clickable controller prompt item for the bottom glass footer pill.
    component FooterPrompt: Item {
        id: fp
        required property int button
        property int secondButton: -1
        required property string label
        property bool clickable: true
        signal triggered()

        implicitWidth: fpRow.implicitWidth
        implicitHeight: 32 * canvas.px
        width: implicitWidth
        height: implicitHeight

        Row {
            id: fpRow
            anchors.verticalCenter: parent.verticalCenter
            spacing: 6 * canvas.px
            Kit.PadGlyph { anchors.verticalCenter: parent.verticalCenter; width: 22 * canvas.px; height: 22 * canvas.px; family: canvas.padFamily; button: fp.button; ink: Kit.Tokens.text }
            Kit.PadGlyph { visible: fp.secondButton >= 0; anchors.verticalCenter: parent.verticalCenter; width: 22 * canvas.px; height: 22 * canvas.px; family: canvas.padFamily; button: fp.secondButton >= 0 ? fp.secondButton : fp.button; ink: Kit.Tokens.text }
            CardLine { anchors.verticalCenter: parent.verticalCenter; unit: canvas.px; boardLine: true; text: fp.label; size: 15; weight: Font.DemiBold; color: Kit.Tokens.muted }
        }
        MouseArea {
            anchors.fill: parent
            enabled: fp.clickable
            cursorShape: fp.clickable ? Qt.PointingHandCursor : Qt.ArrowCursor
            onClicked: fp.triggered()
        }
    }

    FocusScope {
        id: root
        objectName: "controllersBoard"
        anchors.fill: parent
        focus: true

        readonly property real px: canvas.px
        readonly property real outerMargin: 64 * root.px
        readonly property real sideW: 300 * root.px
        readonly property real colGap: 26 * root.px
        readonly property real mainW: Math.max(600 * root.px, root.width - root.outerMargin * 2 - root.sideW - root.colGap)

        Component.onCompleted: root.forceActiveFocus()
        Keys.onPressed: (event) => {
            if (canvas.settings.listening) {
                if (event.isAutoRepeat) {
                    event.accepted = true
                    return
                }
                if (canvas.settings.listeningPad && (event.key === Qt.Key_Escape || event.key === Qt.Key_Back)) {
                    canvas.settings.back()
                    event.accepted = true
                    return
                }
                event.accepted = canvas.settings.heardKey(event.key, event.modifiers)
                return
            }
            if (event.key === Qt.Key_Escape || event.key === Qt.Key_Back) {
                canvas.settings.back()
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_PageUp) {
                canvas.settings.shoulder(-1)
                event.accepted = true
                return
            }
            if (event.key === Qt.Key_PageDown) {
                canvas.settings.shoulder(1)
                event.accepted = true
                return
            }
            if (canvas.subIndex === 1) {
                const cur = canvas.settings.padFocus
                if (event.key === Qt.Key_Up) { if (cur > 0) canvas.settings.bindingFocus(cur - 1); event.accepted = true; return }
                if (event.key === Qt.Key_Down) { if (cur + 1 < canvas.controlsList.length) canvas.settings.bindingFocus(cur + 1); event.accepted = true; return }
                if (event.key === Qt.Key_Left || event.key === Qt.Key_Right) { event.accepted = true; return }
                if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) {
                    canvas.settings.bindingAccept()
                    event.accepted = true
                    return
                }
                if (event.key === Qt.Key_Delete || event.key === Qt.Key_Backspace) {
                    canvas.settings.act(canvas.ui.clearAct ?? "")
                    event.accepted = true
                    return
                }
            }
        }

        Connections {
            target: Kit.PadRouter
            enabled: canvas.inputs && canvas.settings.bindingsShown && !canvas.settings.listeningPad && !canvas.settings.typing
            function onPressed(button, repeat, jump) { canvas.settings.bindingPadButton(button, repeat) }
        }
        Timer {
            interval: 16
            repeat: true
            running: canvas.inputs && canvas.settings.bindingsShown && !canvas.settings.typing && Kit.PadRouter.clockRunning && Kit.PadRouter.pending
            onTriggered: Kit.PadRouter.pump()
        }
        // Automatically cancels pad rebind capture after 5 seconds without input.
        Timer {
            interval: 5000
            running: canvas.settings.listeningPad
            onTriggered: canvas.settings.back()
        }

        Rectangle {
            anchors.fill: parent
            color: Kit.Tokens.surface
        }

        EclipseLimbBackdrop {
            objectName: "controllersBackdrop"
            anchors.fill: parent
            unit: root.px
            pixelScale: canvas.unit
            accentOverride: Kit.Tokens.accent
        }

        // Top Breadcrumb Header
        Item {
            id: headerBar
            x: root.outerMargin
            y: 36 * root.px
            width: root.width - root.outerMargin * 2
            height: 58 * root.px

            Row {
                id: crumbRow
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                spacing: 12 * root.px

                CardLine {
                    anchors.verticalCenter: parent.verticalCenter
                    unit: root.px
                    boardLine: true
                    text: canvas.board.crumbSettings ?? ""
                    size: 18
                    color: ThemeInk.dim
                }
                CardLine { anchors.verticalCenter: parent.verticalCenter; unit: root.px; boardLine: true; text: canvas.board.crumbSlash ?? ""; size: 18; color: ThemeInk.dim }
                CardLine {
                    anchors.verticalCenter: parent.verticalCenter
                    unit: root.px
                    boardLine: true
                    text: canvas.board.crumbControllers ?? ""
                    size: 18
                    color: ThemeInk.dim
                }
                CardLine { anchors.verticalCenter: parent.verticalCenter; unit: root.px; boardLine: true; text: canvas.board.crumbSlash ?? ""; size: 18; color: ThemeInk.dim }
                CardLine {
                    objectName: "ctrlCrumbSub"
                    anchors.verticalCenter: parent.verticalCenter
                    unit: root.px
                    boardLine: true
                    text: canvas.ui.crumbSub ?? ""
                    size: 24
                    weight: Font.Bold
                    color: Kit.Tokens.text
                }
            }
            MouseArea {
                anchors.fill: crumbRow
                cursorShape: Qt.PointingHandCursor
                onClicked: canvas.settings.back()
            }

            Row {
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                spacing: 14 * root.px
                visible: canvas.clockText.length > 0
                CardLine {
                    anchors.verticalCenter: parent.verticalCenter
                    unit: root.px
                    boardLine: true
                    text: canvas.clockText
                    size: 20
                    weight: Font.DemiBold
                    color: Kit.Tokens.text
                }
            }
        }

        // Main Workspace: Left Sidenav + Main Canvas
        Row {
            x: root.outerMargin
            y: 110 * root.px
            width: root.width - root.outerMargin * 2
            height: root.height - y - 76 * root.px
            spacing: root.colGap

            // LEFT COLUMN: Pilot .ctrl-sidenav
            Rectangle {
                id: sideNav
                objectName: "ctrlSideNav"
                width: root.sideW
                height: parent.height
                radius: 20 * root.px
                color: ThemeInk.glass
                border.width: 1 * root.px
                border.color: ThemeInk.hairline

                Flickable {
                    id: sideFlick
                    objectName: "ctrlSidebarFlick"
                    anchors.fill: parent
                    anchors.margins: 16 * root.px
                    contentHeight: sideCol.height
                    clip: true
                    readonly property string trackedConsole: canvas.consoleKey
                    readonly property int trackedSideCursor: canvas.sideFocused ? (canvas.board.sideCursor ?? 0) : -1
                    onTrackedConsoleChanged: {
                        const list = canvas.board.allConsoles ?? []
                        const idx = list.findIndex((c) => c.key === sideFlick.trackedConsole)
                        if (idx < 0) return
                        const top = consoleListCol.mapToItem(sideCol, 0, idx * 40 * root.px).y
                        const maxY = Math.max(0, sideFlick.contentHeight - sideFlick.height)
                        if (top < sideFlick.contentY) sideFlick.contentY = Math.max(0, top)
                        else if (top + 36 * root.px > sideFlick.contentY + sideFlick.height) sideFlick.contentY = Math.min(maxY, top + 36 * root.px - sideFlick.height)
                    }
                    onTrackedSideCursorChanged: {
                        if (sideFlick.trackedSideCursor < 0) return
                        const kind = canvas.board.sideFocusedKind ?? 0
                        const idx = canvas.board.sideFocusedIdx ?? 0
                        let targetItem = sideCol
                        let offsetY = 0
                        let itemH = 40 * root.px
                        if (kind === 1) { targetItem = sideNavCol; offsetY = idx * 46 * root.px; itemH = 40 * root.px }
                        else if (kind === 2) { targetItem = sideModeRow; offsetY = 0; itemH = 34 * root.px }
                        else if (kind === 3) { targetItem = sideProfCol; offsetY = idx * 40 * root.px; itemH = 34 * root.px }
                        else if (kind === 4) { targetItem = sideProfActions; offsetY = 0; itemH = 30 * root.px }
                        else if (kind === 5) { targetItem = sidePlayerFlow; offsetY = Math.floor(idx / 4) * 40 * root.px; itemH = 34 * root.px }
                        else if (kind === 6) { targetItem = consoleListCol; offsetY = idx * 40 * root.px; itemH = 36 * root.px }
                        const top = targetItem.mapToItem(sideCol, 0, offsetY).y
                        const maxY = Math.max(0, sideFlick.contentHeight - sideFlick.height)
                        if (top < sideFlick.contentY) sideFlick.contentY = Math.max(0, top)
                        else if (top + itemH > sideFlick.contentY + sideFlick.height) sideFlick.contentY = Math.min(maxY, top + itemH - sideFlick.height)
                    }

                    Column {
                        id: sideCol
                        width: parent.width
                        spacing: 12 * root.px

                        Rectangle {
                            objectName: "ctrlBackOverview"
                            visible: !canvas.fromCard
                            width: parent.width
                            height: 36 * root.px
                            radius: 10 * root.px
                            color: Qt.rgba(1, 1, 1, 0.04)
                            border.width: 1 * root.px
                            border.color: ThemeInk.hairline
                            CardLine {
                                anchors.verticalCenter: parent.verticalCenter
                                x: 12 * root.px
                                unit: root.px
                                boardLine: true
                                text: canvas.ui.backOverview ?? ""
                                size: 13
                                color: Kit.Tokens.muted
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: canvas.settings.bindingSettings()
                            }
                        }

                        CardLine { unit: root.px; boardLine: true; text: canvas.ui.setupHeading ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.dim }

                        Column {
                            id: sideNavCol
                            width: parent.width
                            spacing: 6 * root.px
                            Repeater {
                                model: canvas.sideNavItems
                                Rectangle {
                                    id: navBtn
                                    required property int index
                                    required property var modelData
                                    readonly property bool active: navBtn.modelData.active === true
                                    readonly property bool focused: navBtn.modelData.focused === true
                                    objectName: "ctrlNav." + navBtn.index
                                    width: parent.width
                                    height: 40 * root.px
                                    radius: 12 * root.px
                                    color: (navBtn.active || navBtn.focused) ? Kit.Tokens.surfaceRaised : "transparent"
                                    border.width: navBtn.focused ? 2 * root.px : (navBtn.active ? 1 * root.px : 0)
                                    border.color: Kit.Tokens.accent
                                    opacity: canvas.fromCard && !navBtn.active ? 0.45 : 1.0

                                    CardLine {
                                        anchors.verticalCenter: parent.verticalCenter
                                        x: 12 * root.px
                                        unit: root.px
                                        boardLine: true
                                        text: navBtn.modelData.label ?? ""
                                        size: 14
                                        weight: (navBtn.active || navBtn.focused) ? Font.Bold : Font.DemiBold
                                        color: (navBtn.active || navBtn.focused) ? Kit.Tokens.text : Kit.Tokens.muted
                                    }

                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        enabled: !canvas.fromCard
                                        onClicked: canvas.settings.bindingSetSub(navBtn.modelData.id ?? "")
                                    }
                                }
                            }
                        }

                        // Mapping-specific context selectors
                        Column {
                            visible: canvas.subIndex === 1
                            width: parent.width
                            spacing: 10 * root.px

                            Rectangle { width: parent.width; height: 1 * root.px; color: ThemeInk.hairline }

                            // Gamepad / Keyboard Mode Toggle
                            Row {
                                id: sideModeRow
                                width: parent.width
                                spacing: 6 * root.px
                                Rectangle {
                                    objectName: "ctrlModePad"
                                    width: (parent.width - 6 * root.px) / 2
                                    height: 34 * root.px
                                    radius: 17 * root.px
                                    color: !canvas.keysMode ? Kit.Tokens.accent : ThemeInk.rowSurface
                                    border.width: canvas.board.modePadFocused === true ? 2 * root.px : 0
                                    border.color: canvas.board.modePadFocused === true ? (!canvas.keysMode ? Kit.Tokens.text : Kit.Tokens.accent) : "transparent"
                                    CardLine {
                                        anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.gamepadTab ?? ""; size: 13
                                        weight: Font.Bold; color: !canvas.keysMode ? Kit.Tokens.overAccent : Kit.Tokens.text
                                    }
                                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.bindingSetMode(false) }
                                }
                                Rectangle {
                                    objectName: "ctrlModeKey"
                                    width: (parent.width - 6 * root.px) / 2
                                    height: 34 * root.px
                                    radius: 17 * root.px
                                    color: canvas.keysMode ? Kit.Tokens.accent : ThemeInk.rowSurface
                                    border.width: canvas.board.modeKeyFocused === true ? 2 * root.px : 0
                                    border.color: canvas.board.modeKeyFocused === true ? (canvas.keysMode ? Kit.Tokens.text : Kit.Tokens.accent) : "transparent"
                                    CardLine {
                                        anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.keyboardTab ?? ""; size: 13
                                        weight: Font.Bold; color: canvas.keysMode ? Kit.Tokens.overAccent : Kit.Tokens.text
                                    }
                                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.bindingSetMode(true) }
                                }
                            }

                            // Profiles List
                            Column {
                                visible: !canvas.keysMode
                                width: parent.width
                                spacing: 6 * root.px
                                CardLine { unit: root.px; boardLine: true; text: canvas.ui.profileHeading ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.dim }
                                Column {
                                    id: sideProfCol
                                    width: parent.width
                                    spacing: 6 * root.px
                                    Repeater {
                                        model: canvas.profilesList
                                        Rectangle {
                                            id: profRow
                                            required property int index
                                            required property var modelData
                                            objectName: "ctrlProfile." + profRow.index
                                            width: parent.width
                                            height: 34 * root.px
                                            radius: 10 * root.px
                                            color: (profRow.modelData.active === true || profRow.modelData.focused === true) ? Kit.Tokens.surfaceRaised : ThemeInk.rowSurface
                                            border.width: profRow.modelData.focused === true ? 2 * root.px : (profRow.modelData.active === true ? 1 * root.px : 0)
                                            border.color: Kit.Tokens.accent

                                            Row {
                                                anchors.fill: parent
                                                anchors.leftMargin: 10 * root.px
                                                anchors.rightMargin: 10 * root.px
                                                spacing: 6 * root.px
                                                CardLine {
                                                    width: parent.width - 66 * root.px
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    elide: Text.ElideRight
                                                    unit: root.px
                                                    boardLine: true
                                                    text: profRow.modelData.name ?? ""
                                                    size: 13
                                                    weight: profRow.modelData.active === true ? Font.Bold : Font.Normal
                                                    color: Kit.Tokens.text
                                                }
                                                CardLine {
                                                    visible: profRow.modelData.isDefault === true
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    unit: root.px
                                                    boardLine: true
                                                    text: canvas.ui.startsBadge ?? ""
                                                    size: 11
                                                    color: Kit.Tokens.accent
                                                }
                                            }
                                            MouseArea {
                                                anchors.fill: parent
                                                cursorShape: Qt.PointingHandCursor
                                                onClicked: canvas.settings.bindingSetProfile(profRow.modelData.name ?? "")
                                            }
                                        }
                                    }
                                }
                                Row {
                                    id: sideProfActions
                                    width: parent.width
                                    spacing: 6 * root.px
                                    Rectangle {
                                        objectName: "ctrlNewProfileBtn"
                                        width: (parent.width - 12 * root.px) / 3
                                        height: 30 * root.px
                                        radius: 10 * root.px
                                        color: canvas.board.newProfileFocused === true ? Kit.Tokens.surfaceRaised : ThemeInk.rowSurface
                                        border.width: canvas.board.newProfileFocused === true ? 2 * root.px : 1 * root.px
                                        border.color: canvas.board.newProfileFocused === true ? Kit.Tokens.accent : ThemeInk.hairline
                                        CardLine { anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.newBtn ?? ""; size: 12; color: Kit.Tokens.text }
                                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.bindingNewProfile() }
                                    }
                                    Rectangle {
                                        objectName: "ctrlMakeDefaultBtn"
                                        width: (parent.width - 12 * root.px) / 3
                                        height: 30 * root.px
                                        radius: 10 * root.px
                                        color: ThemeInk.rowSurface
                                        border.width: 1 * root.px
                                        border.color: ThemeInk.hairline
                                        CardLine { anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.defaultBtn ?? ""; size: 12; color: Kit.Tokens.text }
                                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.bindingMakeDefaultProfile() }
                                    }
                                    Rectangle {
                                        objectName: "ctrlDelProfileBtn"
                                        width: (parent.width - 12 * root.px) / 3
                                        height: 30 * root.px
                                        radius: 10 * root.px
                                        color: ThemeInk.rowSurface
                                        border.width: 1 * root.px
                                        border.color: ThemeInk.hairline
                                        CardLine { anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.delBtn ?? ""; size: 12; color: ThemeInk.error }
                                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.bindingDeleteProfile() }
                                    }
                                }
                            }

                            // Player Seat Selector (supports 1..4+ without min(2) clamp)
                            Column {
                                visible: !canvas.keysMode
                                width: parent.width
                                spacing: 6 * root.px
                                CardLine { unit: root.px; boardLine: true; text: canvas.ui.seatHeading ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.dim }
                                Flow {
                                    id: sidePlayerFlow
                                    width: parent.width
                                    spacing: 6 * root.px
                                    Repeater {
                                        model: canvas.playersList
                                        Rectangle {
                                            id: pBtn
                                            required property int index
                                            required property var modelData
                                            objectName: "ctrlPlayer." + pBtn.index
                                            width: 56 * root.px
                                            height: 34 * root.px
                                            radius: 10 * root.px
                                            color: pBtn.modelData.active === true ? Kit.Tokens.accent : ThemeInk.rowSurface
                                            border.width: pBtn.modelData.focused === true ? 2 * root.px : (pBtn.modelData.active === true ? 0 : 1 * root.px)
                                            border.color: pBtn.modelData.focused === true ? (pBtn.modelData.active === true ? Kit.Tokens.text : Kit.Tokens.accent) : ThemeInk.hairline
                                            CardLine {
                                                anchors.centerIn: parent
                                                unit: root.px
                                                boardLine: true
                                                text: pBtn.modelData.short ?? ""
                                                size: 13
                                                weight: Font.Bold
                                                color: pBtn.modelData.active === true ? Kit.Tokens.overAccent : Kit.Tokens.text
                                            }
                                            MouseArea {
                                                anchors.fill: parent
                                                cursorShape: Qt.PointingHandCursor
                                                onClicked: canvas.settings.bindingPlayer(pBtn.modelData.player ?? 1)
                                            }
                                        }
                                    }
                                }
                            }

                            Rectangle { width: parent.width; height: 1 * root.px; color: ThemeInk.hairline }

                            CardLine { unit: root.px; boardLine: true; text: canvas.ui.allConsolesHeading ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.dim }
                            Column {
                                id: consoleListCol
                                width: parent.width
                                spacing: 4 * root.px
                                Repeater {
                                    model: canvas.allConsoles
                                    Rectangle {
                                        id: cBtn
                                        required property int index
                                        required property var modelData
                                        objectName: "ctrlConsole." + cBtn.index
                                        width: parent.width
                                        height: 36 * root.px
                                        radius: 10 * root.px
                                        color: (cBtn.modelData.active === true || cBtn.modelData.focused === true) ? Kit.Tokens.surfaceRaised : "transparent"
                                        border.width: cBtn.modelData.focused === true ? 2 * root.px : (cBtn.modelData.active === true ? 1 * root.px : 0)
                                        border.color: Kit.Tokens.accent
                                        Row {
                                            anchors.fill: parent
                                            anchors.leftMargin: 10 * root.px
                                            anchors.rightMargin: 10 * root.px
                                            spacing: 8 * root.px
                                            CardPlanet {
                                                anchors.verticalCenter: parent.verticalCenter
                                                unit: root.px
                                                planet: cBtn.modelData.planet ?? 0
                                                side: 18
                                            }
                                            CardLine {
                                                width: parent.width - 54 * root.px
                                                anchors.verticalCenter: parent.verticalCenter
                                                elide: Text.ElideRight
                                                unit: root.px
                                                boardLine: true
                                                text: cBtn.modelData.name ?? ""
                                                size: 13
                                                weight: cBtn.modelData.active === true ? Font.Bold : Font.Normal
                                                color: cBtn.modelData.active === true ? Kit.Tokens.text : Kit.Tokens.muted
                                            }
                                            CardLine {
                                                anchors.verticalCenter: parent.verticalCenter
                                                unit: root.px
                                                boardLine: true
                                                text: "" + (cBtn.modelData.count ?? 0)
                                                size: 11
                                                color: ThemeInk.dim
                                            }
                                        }
                                        MouseArea {
                                            anchors.fill: parent
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: canvas.settings.bindingConsole(cBtn.modelData.key ?? "")
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // MAIN CANVAS (Right side of Sidenav)
            Item {
                id: mainPane
                width: root.mainW
                height: parent.height

                // Live Telemetry Strip + Player 1..N Segmented Pill Bar (Mapping sub-view)
                Item {
                    id: mappingTopStrip
                    visible: canvas.subIndex === 1
                    width: parent.width
                    height: 38 * root.px

                    Row {
                        id: telemetryBar
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 10 * root.px

                        Rectangle {
                            width: connLbl.implicitWidth + 24 * root.px; height: 34 * root.px; radius: 17 * root.px
                            color: ThemeInk.rowSurface; border.width: 1 * root.px; border.color: ThemeInk.hairline
                            CardLine {
                                id: connLbl; anchors.centerIn: parent; unit: root.px; boardLine: true
                                text: canvas.ui.connectedPill ?? ""
                                size: 13; color: Kit.Tokens.text
                            }
                        }
                        Rectangle {
                            width: prmLbl.implicitWidth + 24 * root.px; height: 34 * root.px; radius: 17 * root.px
                            color: ThemeInk.rowSurface; border.width: 1 * root.px; border.color: ThemeInk.hairline
                            CardLine { id: prmLbl; anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.promptsPill ?? ""; size: 13; color: ThemeInk.dim }
                        }
                        Rectangle {
                            width: dzLbl.implicitWidth + 24 * root.px; height: 34 * root.px; radius: 17 * root.px
                            color: ThemeInk.rowSurface; border.width: 1 * root.px; border.color: ThemeInk.hairline
                            CardLine { id: dzLbl; anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.deadzonePill ?? ""; size: 13; color: ThemeInk.dim }
                        }
                    }

                    Row {
                        id: ctrlPlayerTabs
                        objectName: "ctrlPlayerTabs"
                        visible: !canvas.keysMode && canvas.playersList.length > 0
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 6 * root.px

                        Repeater {
                            model: canvas.playersList
                            Rectangle {
                                id: pTab
                                required property int index
                                required property var modelData
                                objectName: "ctrlPlayerTab." + (pTab.modelData.number ?? pTab.modelData.player ?? (pTab.index + 1))
                                width: pTabLbl.implicitWidth + 24 * root.px
                                height: 34 * root.px
                                radius: 17 * root.px
                                color: pTab.modelData.active === true ? Kit.Tokens.accent : ThemeInk.rowSurface
                                border.width: pTab.modelData.active === true ? 0 : 1 * root.px
                                border.color: ThemeInk.hairline
                                CardLine {
                                    id: pTabLbl
                                    anchors.centerIn: parent
                                    unit: root.px
                                    boardLine: true
                                    text: canvas.playersList.length > 4 ? (pTab.modelData.short ?? pTab.modelData.tabLabel ?? "") : (pTab.modelData.tabLabel ?? "")
                                    size: 13
                                    weight: Font.Bold
                                    color: pTab.modelData.active === true ? Kit.Tokens.overAccent : Kit.Tokens.text
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: canvas.settings.bindingPlayer(pTab.modelData.number ?? pTab.modelData.player ?? 1)
                                }
                            }
                        }
                    }
                }

                // Sub-view 0: Players & Seats (1-8).
                Rectangle {
                    objectName: "ctrlPlayersView"
                    visible: canvas.subIndex === 0
                    anchors.fill: parent
                    radius: 20 * root.px
                    color: ThemeInk.glass
                    border.width: 1 * root.px
                    border.color: ThemeInk.hairline

                    Column {
                        anchors.fill: parent
                        anchors.margins: 24 * root.px
                        spacing: 18 * root.px

                        Item {
                            width: parent.width
                            height: 54 * root.px
                            Column {
                                anchors.left: parent.left
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 4 * root.px
                                CardLine { unit: root.px; boardLine: true; text: canvas.ui.playersTitle ?? ""; size: 26; weight: Font.Bold; color: Kit.Tokens.text }
                                CardLine { unit: root.px; boardLine: true; text: canvas.ui.playersSubtitle ?? ""; size: 14; color: ThemeInk.dim }
                            }
                            Rectangle {
                                objectName: "ctrlToggle8Seats"
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                width: s8Lbl.implicitWidth + 28 * root.px
                                height: 38 * root.px
                                radius: 19 * root.px
                                color: ThemeInk.rowSurface
                                border.width: 1 * root.px
                                border.color: Kit.Tokens.accent
                                CardLine {
                                    id: s8Lbl; anchors.centerIn: parent; unit: root.px; boardLine: true
                                    text: canvas.board.showAllSeats === true ? (canvas.ui.seatsShow4 ?? "") : (canvas.ui.seatsShow8 ?? "")
                                    size: 14; weight: Font.DemiBold; color: Kit.Tokens.text
                                }
                                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.bindingToggleAllSeats() }
                            }
                        }

                        // Keyboard Player Assignment Bar
                        Rectangle {
                            width: parent.width
                            height: 54 * root.px
                            radius: 14 * root.px
                            color: ThemeInk.rowSurface
                            border.width: 1 * root.px
                            border.color: ThemeInk.hairline

                            Row {
                                anchors.left: parent.left; anchors.leftMargin: 16 * root.px; anchors.verticalCenter: parent.verticalCenter
                                spacing: 12 * root.px
                                CardLine { anchors.verticalCenter: parent.verticalCenter; unit: root.px; boardLine: true; text: canvas.ui.kbAssignLabel ?? ""; size: 15; weight: Font.DemiBold; color: Kit.Tokens.text }
                            }
                            Row {
                                anchors.right: parent.right; anchors.rightMargin: 16 * root.px; anchors.verticalCenter: parent.verticalCenter
                                spacing: 8 * root.px
                                Repeater {
                                    model: canvas.kbSeatsList
                                    Rectangle {
                                        id: kbP
                                        required property int index
                                        required property var modelData
                                        objectName: "ctrlKbSeat." + kbP.index
                                        width: 52 * root.px; height: 32 * root.px; radius: 16 * root.px
                                        color: kbP.modelData.active === true ? Kit.Tokens.accent : Kit.Tokens.surfaceRaised
                                        CardLine {
                                            anchors.centerIn: parent; unit: root.px; boardLine: true; text: kbP.modelData.label ?? ""
                                            size: 13; weight: Font.Bold; color: kbP.modelData.active === true ? Kit.Tokens.overAccent : Kit.Tokens.text
                                        }
                                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.bindingStepKeyboardPlayer((kbP.modelData.seat ?? 1) - (canvas.board.keyboardPlayer ?? 1)) }
                                    }
                                }
                            }
                        }

                        // 2-Column Player Seat Cards Grid
                        Flickable {
                            width: parent.width
                            height: parent.height - 150 * root.px
                            contentHeight: seatsGrid.height
                            clip: true

                            Grid {
                                id: seatsGrid
                                width: parent.width
                                columns: 2
                                columnSpacing: 14 * root.px
                                rowSpacing: 14 * root.px

                                Repeater {
                                    model: canvas.seatsList
                                    Rectangle {
                                        id: sCard
                                        required property int index
                                        required property var modelData
                                        objectName: "ctrlSeatCard." + sCard.index
                                        width: (seatsGrid.width - 14 * root.px) / 2
                                        height: 112 * root.px
                                        radius: 16 * root.px
                                        color: sCard.modelData.focused === true ? Kit.Tokens.surfaceRaised : ThemeInk.rowSurface
                                        border.width: (sCard.modelData.focused === true || sCard.modelData.pressed === true) ? 2 * root.px : 1 * root.px
                                        border.color: (sCard.modelData.focused === true || sCard.modelData.pressed === true) ? Kit.Tokens.accent : ThemeInk.hairline

                                        Column {
                                            anchors.fill: parent
                                            anchors.margins: 14 * root.px
                                            spacing: 6 * root.px

                                            Row {
                                                width: parent.width
                                                spacing: 10 * root.px
                                                CardLine { unit: root.px; boardLine: true; text: sCard.modelData.seatTitle ?? ""; size: 17; weight: Font.Bold; color: Kit.Tokens.text }
                                                CardLine {
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    unit: root.px; boardLine: true
                                                    text: sCard.modelData.statusLabel ?? ""
                                                    size: 12; weight: Font.Bold
                                                    color: sCard.modelData.connected === true ? ThemeInk.success : (sCard.modelData.reserved === true ? ThemeInk.attention : Kit.Tokens.muted)
                                                }
                                            }
                                            CardLine {
                                                width: parent.width; elide: Text.ElideRight; unit: root.px; boardLine: true
                                                text: sCard.modelData.deviceName ?? ""; size: 14; color: ThemeInk.dim
                                            }
                                            Row {
                                                spacing: 8 * root.px
                                                Rectangle {
                                                    visible: sCard.modelData.connected === true && (sCard.modelData.seat ?? 1) > 1
                                                    width: swLbl.implicitWidth + 18 * root.px; height: 26 * root.px; radius: 13 * root.px
                                                    color: Kit.Tokens.surfaceRaised; border.width: 1 * root.px; border.color: ThemeInk.hairline
                                                    CardLine { id: swLbl; anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.swapP1 ?? ""; size: 11; color: Kit.Tokens.text }
                                                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.bindingSwapSeat(sCard.modelData.seat ?? 2) }
                                                }
                                                Rectangle {
                                                    visible: sCard.modelData.reserved === true
                                                    width: fgLbl.implicitWidth + 18 * root.px; height: 26 * root.px; radius: 13 * root.px
                                                    color: ThemeInk.errorFill; border.width: 1 * root.px; border.color: ThemeInk.error
                                                    CardLine { id: fgLbl; anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.forgetSeat ?? ""; size: 11; color: ThemeInk.error }
                                                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.bindingForgetSeat(sCard.modelData.seat ?? 1) }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Sub-view 2: Global Hotkeys & Guide Chords.
                Rectangle {
                    objectName: "ctrlHotkeysView"
                    visible: canvas.subIndex === 2
                    anchors.fill: parent
                    radius: 20 * root.px
                    color: ThemeInk.glass
                    border.width: 1 * root.px
                    border.color: ThemeInk.hairline

                    Column {
                        anchors.fill: parent
                        anchors.margins: 24 * root.px
                        spacing: 16 * root.px

                        Item {
                            width: parent.width
                            height: 54 * root.px
                            Column {
                                anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter; spacing: 4 * root.px
                                CardLine { unit: root.px; boardLine: true; text: canvas.ui.hotkeysTitle ?? ""; size: 26; weight: Font.Bold; color: Kit.Tokens.text }
                                CardLine { unit: root.px; boardLine: true; text: canvas.ui.hotkeysSubtitle ?? ""; size: 14; color: ThemeInk.dim }
                            }
                            Row {
                                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; spacing: 10 * root.px
                                Rectangle {
                                    objectName: "ctrlGuideChordsToggle"
                                    width: gcWords.implicitWidth + 24 * root.px; height: 38 * root.px; radius: 19 * root.px
                                    color: ThemeInk.rowSurface; border.width: 1 * root.px; border.color: ThemeInk.hairline
                                    CardLine { id: gcWords; anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.guideChordsPill ?? ""; size: 14; weight: Font.DemiBold; color: Kit.Tokens.text }
                                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.bindingCycleHotkeyChord(canvas.ui.guideModeKey ?? "") }
                                }
                                Rectangle {
                                    objectName: "ctrlResetHotkeysBtn"
                                    width: rhWords.implicitWidth + 24 * root.px; height: 38 * root.px; radius: 19 * root.px
                                    color: ThemeInk.errorFill; border.width: 1 * root.px; border.color: ThemeInk.error
                                    CardLine { id: rhWords; anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.resetHotkeys ?? ""; size: 14; weight: Font.DemiBold; color: ThemeInk.error }
                                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.bindingResetHotkeys() }
                                }
                            }
                        }

                        // Column headers
                        Row {
                            width: parent.width
                            CardLine { width: parent.width * 0.42; unit: root.px; boardLine: true; text: canvas.ui.hkColAction ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.dim }
                            CardLine { width: parent.width * 0.26; unit: root.px; boardLine: true; text: canvas.ui.hkColKey ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.dim }
                            CardLine { width: parent.width * 0.32; unit: root.px; boardLine: true; text: canvas.ui.hkColChord ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.dim }
                        }

                        Flickable {
                            width: parent.width
                            height: parent.height - 110 * root.px
                            contentHeight: hkCol.height
                            clip: true

                            Column {
                                id: hkCol
                                width: parent.width
                                spacing: 8 * root.px

                                Repeater {
                                    model: canvas.hotkeysList
                                    Rectangle {
                                        id: hkRow
                                        required property int index
                                        required property var modelData
                                        objectName: "ctrlHotkeyRow." + hkRow.index
                                        width: parent.width
                                        height: 58 * root.px
                                        radius: 14 * root.px
                                        color: (hkRow.modelData.listening === true || hkRow.modelData.focused === true) ? Kit.Tokens.surfaceRaised : ThemeInk.rowSurface
                                        border.width: (hkRow.modelData.listening === true || hkRow.modelData.focused === true) ? 2 * root.px : 1 * root.px
                                        border.color: (hkRow.modelData.listening === true || hkRow.modelData.focused === true) ? Kit.Tokens.accent : ThemeInk.hairline

                                        Row {
                                            anchors.fill: parent
                                            anchors.leftMargin: 16 * root.px
                                            anchors.rightMargin: 16 * root.px

                                            Column {
                                                width: parent.width * 0.42
                                                anchors.verticalCenter: parent.verticalCenter
                                                spacing: 3 * root.px
                                                Row {
                                                    spacing: 8 * root.px
                                                    CardLine { unit: root.px; boardLine: true; text: hkRow.modelData.label ?? ""; size: 16; weight: Font.DemiBold; color: Kit.Tokens.text }
                                                    CardLine { anchors.verticalCenter: parent.verticalCenter; unit: root.px; boardLine: true; text: hkRow.modelData.mode ?? ""; size: 11; color: ThemeInk.dim }
                                                }
                                                CardLine {
                                                    visible: hkRow.modelData.clash === true
                                                    unit: root.px; boardLine: true; text: canvas.ui.hkClashWarn ?? ""; size: 12; color: ThemeInk.attention
                                                }
                                            }

                                            Item {
                                                width: parent.width * 0.26
                                                height: parent.height
                                                Rectangle {
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    width: hkKeyLbl.implicitWidth + 24 * root.px; height: 34 * root.px; radius: 10 * root.px
                                                    color: hkRow.modelData.listening === true ? Kit.Tokens.accent : Kit.Tokens.surfaceRaised
                                                    border.width: 1 * root.px; border.color: ThemeInk.hairline
                                                    CardLine {
                                                        id: hkKeyLbl; anchors.centerIn: parent; unit: root.px; boardLine: true
                                                        text: hkRow.modelData.listening === true ? (canvas.ui.listeningDots ?? "") : (hkRow.modelData.key ?? "")
                                                        size: 14; weight: Font.Bold; family: Kit.Tokens.faceCode
                                                        color: hkRow.modelData.listening === true ? Kit.Tokens.overAccent : Kit.Tokens.text
                                                    }
                                                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.bindingListenHotkey(hkRow.modelData.id ?? "") }
                                                }
                                            }

                                            Item {
                                                width: parent.width * 0.32
                                                height: parent.height
                                                Rectangle {
                                                    objectName: "ctrlHotkeyChord." + hkRow.index
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    width: hkChordLbl.implicitWidth + 24 * root.px; height: 34 * root.px; radius: 10 * root.px
                                                    color: Kit.Tokens.surfaceRaised
                                                    border.width: 1 * root.px; border.color: ThemeInk.hairline
                                                    CardLine {
                                                        id: hkChordLbl; anchors.centerIn: parent; unit: root.px; boardLine: true
                                                        text: hkRow.modelData.chord ?? ""
                                                        size: 13; weight: Font.DemiBold; color: Kit.Tokens.accent
                                                    }
                                                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.bindingCycleHotkeyChord(hkRow.modelData.id ?? "") }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Sub-view 1: Button & Key Mapping (3-column workspace).
                Row {
                    objectName: "ctrlMappingView"
                    visible: canvas.subIndex === 1
                    y: 48 * root.px
                    width: parent.width
                    height: parent.height - 48 * root.px
                    spacing: 22 * root.px

                    // Center Column: Console Mapping Table + Header Bar
                    Rectangle {
                        width: parent.width * 0.60
                        height: parent.height
                        radius: 20 * root.px
                        color: ThemeInk.glass
                        border.width: 1 * root.px
                        border.color: ThemeInk.hairline

                        Column {
                            anchors.fill: parent
                            anchors.margins: 20 * root.px
                            spacing: 14 * root.px

                            Item {
                                width: parent.width
                                height: 52 * root.px
                                Column {
                                    anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter; spacing: 3 * root.px
                                    CardLine { objectName: "ctrlConsoleHeading"; unit: root.px; boardLine: true; text: canvas.board.console ?? ""; size: 24; weight: Font.Bold; color: Kit.Tokens.text }
                                    CardLine { unit: root.px; boardLine: true; text: canvas.ui.mappingSubline ?? ""; size: 13; color: ThemeInk.dim }
                                }
                                Row {
                                    anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; spacing: 8 * root.px

                                    // Variant Switch Pills (Genesis 6-btn/3-btn, PS1 DualShock/Digital)
                                    Repeater {
                                        model: canvas.variantsList
                                        Rectangle {
                                            id: vPill
                                            required property int index
                                            required property var modelData
                                            objectName: "ctrlVariant." + vPill.index
                                            width: vLbl.implicitWidth + 20 * root.px; height: 34 * root.px; radius: 17 * root.px
                                            color: vPill.modelData.active === true ? Kit.Tokens.accent : ThemeInk.rowSurface
                                            border.width: vPill.modelData.active === true ? 0 : 1 * root.px; border.color: ThemeInk.hairline
                                            CardLine {
                                                id: vLbl; anchors.centerIn: parent; unit: root.px; boardLine: true
                                                text: vPill.modelData.label ?? ""; size: 12; weight: Font.Bold
                                                color: vPill.modelData.active === true ? Kit.Tokens.overAccent : Kit.Tokens.text
                                            }
                                            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.bindingSetVariant(vPill.modelData.key ?? "") }
                                        }
                                    }

                                    Rectangle {
                                        objectName: "ctrlWizardBtn"
                                        width: wizLbl.implicitWidth + 22 * root.px; height: 34 * root.px; radius: 17 * root.px
                                        color: canvas.wizardActive ? Kit.Tokens.accent : ThemeInk.rowSurface
                                        border.width: 1 * root.px; border.color: Kit.Tokens.accent
                                        CardLine {
                                            id: wizLbl; anchors.centerIn: parent; unit: root.px; boardLine: true
                                            text: canvas.wizardActive ? (canvas.ui.wizardStop ?? "") : (canvas.ui.wizardStart ?? "")
                                            size: 13; weight: Font.Bold; color: canvas.wizardActive ? Kit.Tokens.overAccent : Kit.Tokens.text
                                        }
                                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.bindingStartWizard() }
                                    }

                                    Rectangle {
                                        objectName: "ctrlResetAllBtn"
                                        width: rstLbl.implicitWidth + 20 * root.px; height: 34 * root.px; radius: 17 * root.px
                                        color: ThemeInk.errorFill; border.width: 1 * root.px; border.color: ThemeInk.error
                                        CardLine { id: rstLbl; anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.resetAll ?? ""; size: 13; weight: Font.Bold; color: ThemeInk.error }
                                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.bindingResetAll() }
                                    }
                                }
                            }

                            // Mapping Table Column Headers
                            Row {
                                width: parent.width
                                CardLine { width: parent.width * 0.44; unit: root.px; boardLine: true; text: canvas.ui.colControl ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.dim }
                                CardLine { width: parent.width * 0.34; unit: root.px; boardLine: true; text: canvas.ui.colInput ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.dim }
                                CardLine { width: parent.width * 0.22; horizontalAlignment: Text.AlignRight; unit: root.px; boardLine: true; text: canvas.ui.colAction ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.dim }
                            }

                            // Scrollable Control Bindings Table
                            Flickable {
                                id: mapFlick
                                width: parent.width
                                height: parent.height - 96 * root.px
                                contentHeight: mapCol.height
                                clip: true
                                readonly property int trackedFocus: canvas.focusIndex
                                readonly property string trackedConsole: canvas.consoleKey
                                onTrackedConsoleChanged: mapFlick.contentY = 0
                                onTrackedFocusChanged: {
                                    const top = mapFlick.trackedFocus * 58 * root.px
                                    const bot = top + 52 * root.px
                                    const maxY = Math.max(0, mapFlick.contentHeight - mapFlick.height)
                                    if (top < mapFlick.contentY) mapFlick.contentY = Math.max(0, top)
                                    else if (bot > mapFlick.contentY + mapFlick.height) mapFlick.contentY = Math.min(maxY, bot - mapFlick.height)
                                }

                                Column {
                                    id: mapCol
                                    width: parent.width
                                    spacing: 6 * root.px

                                    Repeater {
                                        model: canvas.controlsList
                                        Rectangle {
                                            id: cRow
                                            required property int index
                                            required property var modelData
                                            objectName: "ctrlRow." + cRow.index
                                            width: parent.width
                                            height: 52 * root.px
                                            radius: 12 * root.px
                                            color: cRow.modelData.focused === true ? Kit.Tokens.surfaceRaised : ThemeInk.rowSurface
                                            border.width: cRow.modelData.focused === true ? 2 * root.px : 1 * root.px
                                            border.color: cRow.modelData.focused === true ? Kit.Tokens.accent : ThemeInk.hairline

                                            Row {
                                                anchors.fill: parent
                                                anchors.leftMargin: 14 * root.px
                                                anchors.rightMargin: 14 * root.px

                                                Column {
                                                    width: parent.width * 0.44
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    spacing: 2 * root.px
                                                    CardLine { unit: root.px; boardLine: true; text: cRow.modelData.label ?? ""; size: 15; weight: Font.DemiBold; color: Kit.Tokens.text }
                                                    CardLine {
                                                        unit: root.px; boardLine: true; text: cRow.modelData.group ?? ""
                                                        size: 12; color: cRow.modelData.clash === true ? ThemeInk.attention : ThemeInk.dim
                                                    }
                                                }

                                                Item {
                                                    width: parent.width * 0.34
                                                    height: parent.height
                                                    Rectangle {
                                                        anchors.verticalCenter: parent.verticalCenter
                                                        width: bndLbl.implicitWidth + 22 * root.px; height: 32 * root.px; radius: 10 * root.px
                                                        color: cRow.modelData.listening === true ? Kit.Tokens.accent : Kit.Tokens.surface
                                                        border.width: 1 * root.px; border.color: cRow.modelData.listening === true ? Kit.Tokens.accent : ThemeInk.hairline
                                                        CardLine {
                                                            id: bndLbl; anchors.centerIn: parent; unit: root.px; boardLine: true
                                                            text: cRow.modelData.bound ?? ""
                                                            size: 13; weight: Font.Bold; family: Kit.Tokens.faceCode
                                                            color: cRow.modelData.listening === true ? Kit.Tokens.overAccent : Kit.Tokens.text
                                                        }
                                                    }
                                                }

                                                Row {
                                                    width: parent.width * 0.22
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    layoutDirection: Qt.RightToLeft
                                                    spacing: 6 * root.px

                                                    Rectangle {
                                                        objectName: "ctrlRowReset." + cRow.index
                                                        visible: cRow.modelData.bindable === true
                                                        width: 58 * root.px; height: 28 * root.px; radius: 14 * root.px
                                                        color: Kit.Tokens.surface; border.width: 1 * root.px; border.color: ThemeInk.hairline
                                                        CardLine { anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.resetBtn ?? ""; size: 11; color: ThemeInk.dim }
                                                        MouseArea {
                                                            anchors.fill: parent; cursorShape: Qt.PointingHandCursor
                                                            onClicked: {
                                                                canvas.settings.bindingFocus(cRow.index)
                                                                canvas.settings.act(canvas.ui.resetAct ?? "")
                                                            }
                                                        }
                                                    }

                                                    Rectangle {
                                                        visible: cRow.modelData.bindable === true
                                                        width: 68 * root.px; height: 28 * root.px; radius: 14 * root.px
                                                        color: Kit.Tokens.accent
                                                        CardLine { anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.rebindBtn ?? ""; size: 11; weight: Font.Bold; color: Kit.Tokens.overAccent }
                                                        MouseArea {
                                                            anchors.fill: parent; cursorShape: Qt.PointingHandCursor
                                                            onClicked: {
                                                                canvas.settings.bindingFocus(cRow.index)
                                                                canvas.settings.bindingAccept()
                                                            }
                                                        }
                                                    }
                                                }
                                            }

                                            MouseArea {
                                                anchors.fill: parent
                                                z: -1
                                                onClicked: canvas.settings.bindingFocus(cRow.index)
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Right Column: Visual Console Diagram + Focused Control Inspector
                    Rectangle {
                        width: parent.width - parent.width * 0.60 - 22 * root.px
                        height: parent.height
                        radius: 20 * root.px
                        color: ThemeInk.glass
                        border.width: 1 * root.px
                        border.color: ThemeInk.hairline

                        Column {
                            anchors.fill: parent
                            anchors.margins: 20 * root.px
                            spacing: 16 * root.px

                            Rectangle {
                                width: parent.width
                                height: 240 * root.px
                                radius: 16 * root.px
                                color: ThemeInk.rowSurface
                                border.width: 1 * root.px
                                border.color: ThemeInk.hairline

                                Image {
                                    objectName: "ctrlPadDrawing"
                                    anchors.centerIn: parent
                                    width: parent.width - 36 * root.px
                                    height: parent.height - 36 * root.px
                                    source: canvas.settings.padSvg
                                    fillMode: Image.PreserveAspectFit
                                    smooth: true
                                }
                            }

                            CardLine {
                                objectName: "ctrlDetailHeading"
                                width: parent.width
                                unit: root.px
                                text: canvas.board.detailHeading ?? ""
                                size: 20
                                weight: Font.Bold
                                color: Kit.Tokens.text
                                wrapMode: Text.WordWrap
                            }

                            CardLine {
                                width: parent.width
                                unit: root.px
                                text: (canvas.board.detailSubline ?? "").length > 0 ? canvas.board.detailSubline : (canvas.board.detailLine2 ?? "")
                                size: 15
                                color: ThemeInk.body
                                wrapMode: Text.WordWrap
                                lineHeight: 1.45
                                lineHeightMode: Text.ProportionalHeight
                            }

                            CardLine {
                                visible: (canvas.board.detailConflict ?? "").length > 0
                                width: parent.width
                                unit: root.px
                                text: canvas.board.detailConflict ?? ""
                                size: 14
                                color: ThemeInk.attention
                                wrapMode: Text.WordWrap
                            }

                            Rectangle { width: parent.width; height: 1 * root.px; color: ThemeInk.hairline }

                            Column {
                                width: parent.width
                                spacing: 8 * root.px
                                Repeater {
                                    model: canvas.board.whole ?? []
                                    Row {
                                        id: wRow
                                        required property var modelData
                                        width: parent.width
                                        CardLine { width: parent.width * 0.56; unit: root.px; boardLine: true; text: wRow.modelData.name ?? ""; size: 14; color: ThemeInk.dim }
                                        CardLine { width: parent.width * 0.44; horizontalAlignment: Text.AlignRight; unit: root.px; boardLine: true; text: wRow.modelData.value ?? ""; size: 14; weight: Font.DemiBold; color: Kit.Tokens.text }
                                    }
                                }
                            }
                        }
                    }
                }

                // Sub-view 3: Input & Rumble Tester.
                Rectangle {
                    objectName: "ctrlTesterView"
                    visible: canvas.subIndex === 3
                    anchors.fill: parent
                    radius: 20 * root.px
                    color: ThemeInk.glass
                    border.width: 1 * root.px
                    border.color: ThemeInk.hairline

                    Column {
                        anchors.fill: parent
                        anchors.margins: 24 * root.px
                        spacing: 18 * root.px

                        Item {
                            width: parent.width
                            height: 54 * root.px
                            Column {
                                anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter; spacing: 4 * root.px
                                CardLine { unit: root.px; boardLine: true; text: canvas.ui.testerTitle ?? ""; size: 26; weight: Font.Bold; color: Kit.Tokens.text }
                                CardLine { unit: root.px; boardLine: true; text: canvas.ui.testerSubtitle ?? ""; size: 14; color: ThemeInk.dim }
                            }
                            Row {
                                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; spacing: 10 * root.px
                                Rectangle {
                                    objectName: "ctrlTesterSeatBtn"
                                    width: tsLbl.implicitWidth + 24 * root.px; height: 38 * root.px; radius: 19 * root.px
                                    color: (canvas.testerInfo.focusedIndex ?? -1) === 0 ? Kit.Tokens.surfaceRaised : ThemeInk.rowSurface
                                    border.width: (canvas.testerInfo.focusedIndex ?? -1) === 0 ? 2 * root.px : 1 * root.px
                                    border.color: Kit.Tokens.accent
                                    CardLine { id: tsLbl; anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.testerInfo.seatLabel ?? ""; size: 14; weight: Font.Bold; color: Kit.Tokens.text }
                                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.bindingStepTesterSeat() }
                                }
                                Rectangle {
                                    width: rmStatus.implicitWidth + 22 * root.px; height: 38 * root.px; radius: 19 * root.px
                                    color: ThemeInk.rowSurface; border.width: 1 * root.px; border.color: ThemeInk.hairline
                                    CardLine {
                                        id: rmStatus; anchors.centerIn: parent; unit: root.px; boardLine: true
                                        text: canvas.testerInfo.rumblePill ?? ""
                                        size: 13; color: canvas.testerInfo.rumbleEnabled === true ? ThemeInk.success : ThemeInk.dim
                                    }
                                }
                            }
                        }

                        // Dual Vector Scopes
                        Row {
                            width: parent.width
                            height: 290 * root.px
                            spacing: 18 * root.px

                            StickScope {
                                objectName: "ctrlLeftStickScope"
                                width: (parent.width - 18 * root.px) / 2
                                height: parent.height
                                px: root.px
                                title: canvas.ui.leftStickTitle ?? ""
                                coordsLine: canvas.testerInfo.leftCoords ?? ""
                                deadzoneLine: canvas.testerInfo.leftDeadzoneLine ?? ""
                                stickX: canvas.leftStickX !== 0 ? canvas.leftStickX : (canvas.testerInfo.lx ?? 0)
                                stickY: canvas.leftStickY !== 0 ? canvas.leftStickY : (canvas.testerInfo.ly ?? 0)
                                deadzone: canvas.testerInfo.deadzone ?? 0.25
                                activeAxis: canvas.testerInfo.leftActive === true || Math.hypot(stickX, stickY) > deadzone
                            }

                            StickScope {
                                objectName: "ctrlRightStickScope"
                                width: (parent.width - 18 * root.px) / 2
                                height: parent.height
                                px: root.px
                                title: canvas.ui.rightStickTitle ?? ""
                                coordsLine: canvas.testerInfo.rightCoords ?? ""
                                deadzoneLine: canvas.testerInfo.rightDeadzoneLine ?? ""
                                stickX: canvas.rightStickX !== 0 ? canvas.rightStickX : (canvas.testerInfo.rx ?? 0)
                                stickY: canvas.rightStickY !== 0 ? canvas.rightStickY : (canvas.testerInfo.ry ?? 0)
                                deadzone: canvas.testerInfo.deadzone ?? 0.25
                                activeAxis: canvas.testerInfo.rightActive === true || Math.hypot(stickX, stickY) > deadzone
                            }
                        }

                        // Digital Switch Matrix + Rumble Motor Tester
                        Row {
                            width: parent.width
                            height: parent.height - 390 * root.px
                            spacing: 18 * root.px

                            Rectangle {
                                objectName: "ctrlSwitchMatrix"
                                width: parent.width * 0.58
                                height: parent.height
                                radius: 16 * root.px
                                color: ThemeInk.rowSurface
                                border.width: 1 * root.px
                                border.color: ThemeInk.hairline

                                Column {
                                    anchors.fill: parent
                                    anchors.margins: 16 * root.px
                                    spacing: 12 * root.px
                                    CardLine { unit: root.px; boardLine: true; text: canvas.ui.matrixHeading ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.dim }

                                    Grid {
                                        width: parent.width
                                        columns: 4
                                        columnSpacing: 8 * root.px
                                        rowSpacing: 8 * root.px
                                        Repeater {
                                            model: canvas.testerButtons
                                            Rectangle {
                                                id: swCell
                                                required property int index
                                                required property var modelData
                                                readonly property bool isOn: ((canvas.testerInfo.held ?? 0) & (1 << (swCell.modelData.bit ?? 0))) !== 0
                                                objectName: "ctrlSwitch." + swCell.index
                                                width: (parent.width - 24 * root.px) / 4
                                                height: 44 * root.px
                                                radius: 10 * root.px
                                                color: swCell.isOn ? ThemeInk.success : Kit.Tokens.surfaceRaised
                                                border.width: 1 * root.px
                                                border.color: swCell.isOn ? ThemeInk.success : ThemeInk.hairline
                                                CardLine {
                                                    anchors.centerIn: parent; unit: root.px; boardLine: true
                                                    text: swCell.modelData.label ?? ""
                                                    size: 14; weight: Font.Bold
                                                    color: swCell.isOn ? Kit.Tokens.overAccent : Kit.Tokens.text
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            Rectangle {
                                objectName: "ctrlRumblePanel"
                                width: parent.width - parent.width * 0.58 - 18 * root.px
                                height: parent.height
                                radius: 16 * root.px
                                color: ThemeInk.rowSurface
                                border.width: 1 * root.px
                                border.color: ThemeInk.hairline

                                Column {
                                    anchors.fill: parent
                                    anchors.margins: 16 * root.px
                                    spacing: 12 * root.px
                                    Row {
                                        spacing: 8 * root.px
                                        CardLine { unit: root.px; boardLine: true; text: canvas.ui.motorsHeading ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.dim }
                                        Rectangle {
                                            width: 68 * root.px; height: 20 * root.px; radius: 10 * root.px; color: ThemeInk.attentionFill
                                            CardLine { anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.plannedBadge ?? ""; size: 11; weight: Font.Bold; color: ThemeInk.attention }
                                        }
                                    }

                                    Rectangle {
                                        objectName: "ctrlRumbleStrong"
                                        width: parent.width; height: 46 * root.px; radius: 12 * root.px
                                        color: Kit.Tokens.surfaceRaised
                                        border.width: (canvas.testerInfo.focusedIndex ?? -1) === 1 ? 2 * root.px : 1 * root.px
                                        border.color: (canvas.testerInfo.focusedIndex ?? -1) === 1 ? Kit.Tokens.accent : ThemeInk.hairline
                                        opacity: canvas.testerInfo.rumbleEnabled === true ? 1.0 : 0.45
                                        CardLine { anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.strongMotorBtn ?? ""; size: 13; weight: Font.DemiBold; color: Kit.Tokens.text }
                                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; enabled: canvas.testerInfo.rumbleEnabled === true; onClicked: canvas.settings.bindingTestRumble(canvas.ui.strongKey ?? "") }
                                    }

                                    Rectangle {
                                        objectName: "ctrlRumbleWeak"
                                        width: parent.width; height: 46 * root.px; radius: 12 * root.px
                                        color: Kit.Tokens.surfaceRaised
                                        border.width: (canvas.testerInfo.focusedIndex ?? -1) === 2 ? 2 * root.px : 1 * root.px
                                        border.color: (canvas.testerInfo.focusedIndex ?? -1) === 2 ? Kit.Tokens.accent : ThemeInk.hairline
                                        opacity: canvas.testerInfo.rumbleEnabled === true ? 1.0 : 0.45
                                        CardLine { anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.weakMotorBtn ?? ""; size: 13; weight: Font.DemiBold; color: Kit.Tokens.text }
                                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; enabled: canvas.testerInfo.rumbleEnabled === true; onClicked: canvas.settings.bindingTestRumble(canvas.ui.weakKey ?? "") }
                                    }

                                    CardLine {
                                        width: parent.width; unit: root.px
                                        text: (canvas.testerInfo.lastRumbleTest ?? "").length > 0 ? canvas.testerInfo.lastRumbleTest : (canvas.testerInfo.rumbleEnabled === true ? "" : (canvas.ui.motorsDisabledHint ?? ""))
                                        size: 13; color: Kit.Tokens.accent; wrapMode: Text.WordWrap
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Opaque glass bottom footer pill with clickable controller prompts.
        Rectangle {
            id: ctrlFooterHelp
            objectName: "ctrlFooterHelp"
            x: root.outerMargin
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 15 * root.px
            width: ctrlHelpRow.implicitWidth + 36 * root.px
            height: 46 * root.px
            radius: 23 * root.px
            color: ThemeInk.glass
            border.width: 1 * root.px
            border.color: ThemeInk.hairline

            Row {
                id: ctrlHelpRow
                x: 18 * root.px
                anchors.verticalCenter: parent.verticalCenter
                spacing: 20 * root.px

                FooterPrompt {
                    objectName: "ctrlHelpRebind"
                    visible: canvas.subIndex === 1
                    button: Kit.Pad.Accept
                    label: canvas.ui.helpRebind ?? ""
                    onTriggered: canvas.settings.bindingAccept()
                }
                FooterPrompt {
                    objectName: "ctrlHelpBack"
                    button: Kit.Pad.Back
                    label: canvas.ui.helpBack ?? ""
                    onTriggered: canvas.settings.back()
                }
                FooterPrompt {
                    objectName: "ctrlHelpNav"
                    visible: canvas.subIndex === 1
                    button: Kit.Pad.Up
                    secondButton: Kit.Pad.Down
                    label: canvas.ui.helpNav ?? ""
                    clickable: false
                }
                FooterPrompt {
                    objectName: "ctrlHelpClear"
                    visible: canvas.subIndex === 1
                    button: Kit.Pad.Screensaver
                    label: canvas.ui.helpClear ?? ""
                    onTriggered: canvas.settings.act(canvas.ui.clearAct ?? "")
                }
                FooterPrompt {
                    objectName: "ctrlHelpReset"
                    visible: canvas.subIndex === 1
                    button: Kit.Pad.Search
                    label: canvas.ui.helpReset ?? ""
                    onTriggered: canvas.settings.act(canvas.ui.resetAct ?? "")
                }
                FooterPrompt {
                    objectName: "ctrlHelpLbRb"
                    visible: canvas.subIndex === 1
                    button: Kit.Pad.PageUp
                    secondButton: Kit.Pad.PageDown
                    label: canvas.ui.helpConsole ?? ""
                    onTriggered: canvas.settings.shoulder(1)
                }
                FooterPrompt {
                    objectName: "help-Player"
                    visible: canvas.subIndex === 1 && !canvas.keysMode && canvas.playersList.length > 1
                    button: Kit.Pad.First
                    secondButton: Kit.Pad.Last
                    label: canvas.ui.helpPlayer ?? ""
                    onTriggered: canvas.settings.bindingStepPlayer(1)
                }
            }
        }

        // Centered rebind capture modal shown while listening for a new pad or keyboard input.
        Item {
            id: rebindOverlay
            objectName: "ctrlRebindPopup"
            visible: canvas.capturing
            anchors.fill: parent
            z: 20

            Rectangle {
                anchors.fill: parent
                color: Qt.rgba(4 / 255, 6 / 255, 12 / 255, 0.74)
            }
            MouseArea { anchors.fill: parent }

            Rectangle {
                anchors.centerIn: parent
                width: 500 * root.px
                height: modalCol.implicitHeight + 56 * root.px
                radius: 24 * root.px
                color: Kit.Tokens.surfaceRaised
                border.width: 1.5 * root.px
                border.color: Kit.Tokens.accent

                Column {
                    id: modalCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.leftMargin: 28 * root.px
                    anchors.rightMargin: 28 * root.px
                    spacing: 14 * root.px

                    Item {
                        width: parent.width
                        height: 26 * root.px
                        CardLine {
                            anchors.left: parent.left
                            anchors.verticalCenter: parent.verticalCenter
                            unit: root.px
                            boardLine: true
                            text: canvas.rebindModal.console ?? ""
                            capitalization: Font.AllUppercase
                            spacing: 1.4
                            size: 12
                            weight: Font.Bold
                            color: Kit.Tokens.accent
                        }
                        Rectangle {
                            visible: (canvas.rebindModal.wizardStep ?? "").length > 0
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            width: wizStepLbl.implicitWidth + 18 * root.px
                            height: 24 * root.px
                            radius: 12 * root.px
                            color: Kit.Tokens.accent
                            CardLine {
                                id: wizStepLbl
                                anchors.centerIn: parent
                                unit: root.px
                                boardLine: true
                                text: canvas.rebindModal.wizardStep ?? ""
                                size: 11
                                weight: Font.Bold
                                color: Kit.Tokens.overAccent
                            }
                        }
                    }

                    Column {
                        width: parent.width
                        spacing: 4 * root.px
                        CardLine {
                            objectName: "ctrlRebindMapping"
                            unit: root.px
                            boardLine: true
                            text: canvas.rebindModal.controlLabel ?? ""
                            size: 28
                            weight: Font.Bold
                            color: Kit.Tokens.text
                        }
                        CardLine {
                            unit: root.px
                            boardLine: true
                            text: canvas.rebindModal.controlGroup ?? ""
                            size: 13
                            color: ThemeInk.dim
                        }
                    }

                    Rectangle {
                        width: parent.width
                        height: 46 * root.px
                        radius: 12 * root.px
                        color: ThemeInk.rowSurface
                        border.width: 1 * root.px
                        border.color: ThemeInk.hairline
                        CardLine {
                            anchors.left: parent.left
                            anchors.leftMargin: 14 * root.px
                            anchors.verticalCenter: parent.verticalCenter
                            unit: root.px
                            boardLine: true
                            text: canvas.rebindModal.currentLabel ?? ""
                            size: 13
                            color: ThemeInk.dim
                        }
                        Rectangle {
                            anchors.right: parent.right
                            anchors.rightMargin: 10 * root.px
                            anchors.verticalCenter: parent.verticalCenter
                            width: curBindLbl.implicitWidth + 20 * root.px
                            height: 28 * root.px
                            radius: 8 * root.px
                            color: Kit.Tokens.surface
                            border.width: 1 * root.px
                            border.color: ThemeInk.hairline
                            CardLine {
                                id: curBindLbl
                                objectName: "ctrlRebindCurrent"
                                anchors.centerIn: parent
                                unit: root.px
                                boardLine: true
                                text: canvas.rebindModal.currentBinding ?? ""
                                size: 13
                                weight: Font.Bold
                                family: Kit.Tokens.faceCode
                                color: Kit.Tokens.text
                            }
                        }
                    }

                    Rectangle {
                        width: parent.width
                        height: promptLbl.implicitHeight + 24 * root.px
                        radius: 12 * root.px
                        color: Qt.alpha(Kit.Tokens.accent, 0.12)
                        border.width: 1 * root.px
                        border.color: Qt.alpha(Kit.Tokens.accent, 0.45)
                        CardLine {
                            id: promptLbl
                            objectName: "ctrlRebindPrompt"
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.leftMargin: 14 * root.px
                            anchors.rightMargin: 14 * root.px
                            unit: root.px
                            boardLine: true
                            wrapMode: Text.WordWrap
                            text: canvas.rebindModal.prompt ?? ""
                            size: 15
                            weight: Font.DemiBold
                            color: Kit.Tokens.accent
                        }
                    }

                    Item {
                        width: parent.width
                        height: Math.max(hintLbl.implicitHeight, 34 * root.px)
                        CardLine {
                            id: hintLbl
                            anchors.left: parent.left
                            anchors.right: cancelBtn.left
                            anchors.rightMargin: 14 * root.px
                            anchors.verticalCenter: parent.verticalCenter
                            unit: root.px
                            boardLine: true
                            wrapMode: Text.WordWrap
                            text: canvas.rebindModal.hint ?? ""
                            size: 12.5
                            color: ThemeInk.dim
                        }
                        Rectangle {
                            id: cancelBtn
                            objectName: "ctrlRebindCancel"
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            width: cancelLbl.implicitWidth + 24 * root.px
                            height: 34 * root.px
                            radius: 17 * root.px
                            color: ThemeInk.rowSurface
                            border.width: 1 * root.px
                            border.color: ThemeInk.hairline
                            CardLine {
                                id: cancelLbl
                                anchors.centerIn: parent
                                unit: root.px
                                boardLine: true
                                text: canvas.rebindModal.cancelBtn ?? ""
                                size: 13
                                weight: Font.DemiBold
                                color: Kit.Tokens.text
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: canvas.settings.back()
                            }
                        }
                    }
                }
            }
        }
    }
    }
}
