pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Theme

// Opaque bottom footer for Consoles: left 5-prompt help pill and right scrub-dot telemetry pill.
Item {
    id: footer
    objectName: "consolesFooter"
    required property real unit
    required property color panelFill
    required property color panelBorder
    required property bool hasShownConsole
    required property int focusPosition
    required property int totalCards
    signal openConsoleRequested()
    signal optionsRequested()
    signal sortRequested()
    signal jumpSystemRequested()

    height: 46 * footer.unit

    Rectangle {
        id: consolesHelp
        objectName: "consolesHelp"
        x: 0
        anchors.verticalCenter: parent.verticalCenter
        width: consolesHelpRow.implicitWidth + 36 * footer.unit
        height: 46 * footer.unit
        radius: 23 * footer.unit
        color: footer.panelFill
        border.width: 1 * footer.unit
        border.color: footer.panelBorder
        Row {
            id: consolesHelpRow
            x: 18 * footer.unit
            anchors.verticalCenter: parent.verticalCenter
            spacing: 20 * footer.unit
            FooterPrompt {
                objectName: "help-OpenConsole"
                wordsItem.objectName: "helpWords-OpenConsole"
                unit: footer.unit
                button: PadGlyph.Accept
                lead: true
                label: Words.consolesOpenConsole
                onTriggered: footer.openConsoleRequested()
            }
            FooterPrompt {
                objectName: "help-Options"
                wordsItem.objectName: "helpWords-Options"
                unit: footer.unit
                button: PadGlyph.Screensaver
                label: footer.hasShownConsole ? Words.consolesConsoleSettings : Words.consolesRandomGame
                onTriggered: footer.optionsRequested()
            }
            FooterPrompt {
                objectName: "help-Sort"
                wordsItem.objectName: "helpWords-Sort"
                unit: footer.unit
                button: PadGlyph.Search
                label: Words.consolesSortConsoles
                onTriggered: footer.sortRequested()
            }
            FooterPrompt {
                objectName: "help-JumpSystem"
                wordsItem.objectName: "helpWords-JumpSystem"
                unit: footer.unit
                button: PadGlyph.First
                secondButton: PadGlyph.Last
                label: Words.consolesJumpSystem
                onTriggered: footer.jumpSystemRequested()
            }
            FooterPrompt {
                objectName: "help-SwitchTab"
                wordsItem.objectName: "helpWords-SwitchTab"
                unit: footer.unit
                button: PadGlyph.PageUp
                secondButton: PadGlyph.PageDown
                label: Words.homeSwitchTab
                onTriggered: Actions.stepSection(1)
            }
        }
    }

    Rectangle {
        id: consolesSummaryPill
        objectName: "consolesSummaryPill"
        x: parent.width - width
        anchors.verticalCenter: parent.verticalCenter
        width: summaryRow.implicitWidth + 32 * footer.unit
        height: 46 * footer.unit
        radius: 23 * footer.unit
        color: footer.panelFill
        border.width: 1 * footer.unit
        border.color: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 0.24)
        Row {
            id: summaryRow
            anchors.centerIn: parent
            spacing: 14 * footer.unit
            Row {
                id: scrubDots
                objectName: "consolesScrubDots"
                visible: footer.totalCards > 0
                anchors.verticalCenter: parent.verticalCenter
                height: 6 * footer.unit
                spacing: 5 * footer.unit
                readonly property int dotCount: Math.min(10, footer.totalCards)
                readonly property int activeDot: footer.totalCards <= 1 ? 0 : Math.min(scrubDots.dotCount - 1, Math.round((footer.focusPosition - 1) * (scrubDots.dotCount - 1) / Math.max(1, footer.totalCards - 1)))
                Repeater {
                    model: scrubDots.dotCount
                    Rectangle {
                        required property int index
                        readonly property bool current: index === scrubDots.activeDot
                        width: (current ? 18 : 6) * footer.unit
                        height: 6 * footer.unit
                        radius: 3 * footer.unit
                        color: current ? Tokens.accent : Qt.rgba(Tokens.muted.r, Tokens.muted.g, Tokens.muted.b, 0.38)
                        Behavior on width { enabled: !Tokens.reducedMotion; NumberAnimation { duration: 150; easing.type: Easing.OutCubic } }
                    }
                }
            }
            Line {
                id: consolePlace
                objectName: "consolePlace"
                unit: footer.unit
                anchors.verticalCenter: parent.verticalCenter
                text: Words.consolesScrubTelemetry(footer.focusPosition, footer.totalCards, Library.gameCount)
                family: Tokens.faceCode
                color: Tokens.muted
                size: 13
                weight: Font.Normal
            }
        }
    }
}
