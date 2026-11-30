pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Theme

// Global 4-tab header nav with active underline, Settings & Tools attention dot, and LB/RB hint pill.
Row {
    id: root
    required property real unit
    required property var controller
    property real size: 22
    property real gap: 34
    property real underGap: 10
    property real underline: 3
    property bool showHint: true
    readonly property bool toolAttention: {
        void attentionTracker.revision;
        void Tools.count;
        void Tools.summary;
        for (let i = 0; i < toolsWatch.count; i++) {
            const item = toolsWatch.itemAt(i) as AttentionFlag;
            if (item && item.attention)
                return true;
        }
        for (let i = 0; i < placesWatch.count; i++) {
            const item = placesWatch.itemAt(i) as AttentionFlag;
            if (item && item.attention)
                return true;
        }
        return false;
    }
    readonly property string lbLabel: lbGlyph.letter.length > 0 ? lbGlyph.letter : lbGlyph.name.toUpperCase()
    readonly property string rbLabel: rbGlyph.letter.length > 0 ? rbGlyph.letter : rbGlyph.name.toUpperCase()
    readonly property var keys: {
        const out = [];
        for (let i = 0; i < sections.count; i++)
            out.push((sections.itemAt(i) as Entry)?.key ?? "");
        return out;
    }
    objectName: "nav"
    spacing: root.gap * root.unit
    Accessible.role: Accessible.PageTabList
    Ink {
        id: ink
    }
    PadGlyph {
        id: lbGlyph
        visible: false
        family: Device.family
        button: PadGlyph.PageUp
    }
    PadGlyph {
        id: rbGlyph
        visible: false
        family: Device.family
        button: PadGlyph.PageDown
    }
    Item {
        id: attentionTracker
        visible: false
        property int revision: 0
        component AttentionFlag: Item {
            required property bool attention
            onAttentionChanged: attentionTracker.revision++
        }
        Repeater {
            id: toolsWatch
            model: Tools.entries
            delegate: AttentionFlag {}
        }
        Repeater {
            id: placesWatch
            model: Library.places
            delegate: AttentionFlag {}
        }
    }
    Binding {
        target: root.controller
        property: "sections"
        value: root.visible ? root.keys : []
    }
    Binding {
        target: root.controller
        property: "selectedSection"
        value: root.visible ? Library.section : ""
    }
    Connections {
        target: root.controller
        enabled: root.visible
        function onSectionChosen(key) { Actions.openSection(key) }
    }
    component Entry: Item {
        id: entry
        required property int index
        required property string key
        required property string name
        readonly property bool current: entry.key === Library.section
        readonly property bool showAttention: entry.index === sections.count - 1 && root.toolAttention
        objectName: "nav." + entry.key
        width: words.width + (entry.showAttention ? 13 * root.unit : 0)
        height: words.height + (root.underGap + root.underline) * root.unit
        Accessible.role: Accessible.PageTab
        Accessible.name: entry.name
        Accessible.selected: entry.current
        HoverHandler {
            id: hover
            cursorShape: Qt.PointingHandCursor
        }
        Line {
            id: words
            objectName: "navWords." + entry.key
            unit: root.unit
            text: entry.name
            color: entry.current ? ink.current : (hover.hovered ? Tokens.text : Tokens.muted)
            size: root.size
            weight: entry.current ? Font.DemiBold : Font.Normal
        }
        Rectangle {
            id: attnDot
            objectName: "toolAttnDot"
            visible: entry.showAttention
            x: words.width + 6 * root.unit
            y: (words.height - height) / 2
            width: 7 * root.unit
            height: 7 * root.unit
            radius: width / 2
            color: Tokens.attention
        }
        Rectangle {
            objectName: "navUnderline." + entry.key
            y: entry.height - height
            width: entry.width
            height: root.underline * root.unit
            radius: 2 * root.unit
            color: Tokens.accent
            visible: entry.current
        }
        TapHandler {
            onTapped: Actions.openSection(entry.key)
        }
    }
    Repeater {
        id: sections
        model: Library.sections
        delegate: Entry {}
    }
    Rectangle {
        id: navHint
        objectName: "navHint"
        visible: root.showHint && root.lbLabel.length > 0 && root.rbLabel.length > 0
        y: Math.max(0, (root.height - height) / 2 - 4 * root.unit)
        width: hintRow.width + 20 * root.unit
        height: hintRow.height + 8 * root.unit
        radius: height / 2
        color: ink.isLight ? Qt.rgba(43 / 255, 29 / 255, 63 / 255, 0.06) : Qt.rgba(1, 1, 1, 0.05)
        border.width: root.unit
        border.color: ink.isLight ? Tokens.border : Qt.rgba(1, 1, 1, 0.14)
        Row {
            id: hintRow
            anchors.centerIn: parent
            spacing: 4 * root.unit
            Line {
                unit: root.unit
                text: root.lbLabel
                color: Tokens.muted
                size: 12
                weight: Font.Bold
            }
            Line {
                unit: root.unit
                text: Words.crumb
                color: Tokens.muted
                size: 12
                weight: Font.Bold
            }
            Line {
                unit: root.unit
                text: root.rbLabel
                color: Tokens.muted
                size: 12
                weight: Font.Bold
            }
        }
    }
}
