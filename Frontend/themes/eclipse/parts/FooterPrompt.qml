pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Theme

// Clickable bottom footer prompt supporting single or paired pad glyphs.
Row {
    id: prompt
    required property real unit
    required property string label
    required property int button
    property int secondButton: -1
    property bool lead: false
    property int capitalization: Font.MixedCase
    readonly property alias wordsItem: promptWords
    signal triggered()
    anchors.verticalCenter: parent.verticalCenter
    spacing: prompt.secondButton >= 0 ? 7 * prompt.unit : 8 * prompt.unit
    TapHandler {
        onTapped: prompt.triggered()
    }
    Glyph {
        anchors.verticalCenter: parent.verticalCenter
        unit: prompt.unit
        button: prompt.button
        family: Device.family
        lead: prompt.lead
        leads: prompt.lead
        side: prompt.lead ? 26 : 24
        leadLetterSize: 13.5
        letterSize: 13
        leadWeight: Font.Bold
        boxSide: 24
        boxRadius: 6
        boxPadding: 7
        wordSize: 12
        ring: Tokens.muted
        ink: Tokens.text
        leadFill: Tokens.accent
        leadInk: Tokens.overAccent
    }
    Glyph {
        visible: prompt.secondButton >= 0
        anchors.verticalCenter: parent.verticalCenter
        unit: prompt.unit
        button: prompt.secondButton >= 0 ? prompt.secondButton : PadGlyph.PageDown
        family: Device.family
        leads: false
        boxSide: 24
        boxRadius: 6
        boxPadding: 7
        wordSize: 12
        ring: Tokens.muted
        ink: Tokens.text
    }
    Line {
        id: promptWords
        anchors.verticalCenter: parent.verticalCenter
        unit: prompt.unit
        text: prompt.label
        capitalization: prompt.capitalization
        color: prompt.lead ? Tokens.textStrong : Tokens.text
        size: 15
        weight: Font.Normal
    }
}
