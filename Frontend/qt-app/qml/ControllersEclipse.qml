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

            // Top Breadcrumb Header.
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

            // Main Workspace: Left Sidenav + Main Canvas.
            Row {
                x: root.outerMargin
                y: 110 * root.px
                width: root.width - root.outerMargin * 2
                height: root.height - y - 76 * root.px
                spacing: root.colGap

                ControllersEclipseSideNav {
                    id: sideNav
                    host: canvas
                    width: root.sideW
                    height: parent.height
                }

                Item {
                    id: mainPane
                    width: root.mainW
                    height: parent.height

                    ControllersEclipseMappingView {
                        anchors.fill: parent
                        host: canvas
                    }

                    ControllersEclipseSubViews {
                        anchors.fill: parent
                        host: canvas
                    }

                    ControllersEclipseTesterView {
                        anchors.fill: parent
                        host: canvas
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
