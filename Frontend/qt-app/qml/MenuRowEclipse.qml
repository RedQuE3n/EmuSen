pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// One row of an Eclipse 2.0 drawer or modal card: Continue card, toggle switch, inline slider, stepper, or action row.
Kit.Walkable {
    id: root
    required property real unit
    required property real pixelScale
    required property int rowIndex
    required property int padFamily
    property bool menu: false
    property bool compactDrawer: false
    property bool continueCard: false
    property string continueTitle
    property string continueSubtitle
    property string continuePicture
    property string label
    property string value
    property string icon
    property bool steps: false
    property bool opens: false
    property bool dimmed: false
    property bool sectionEnd: false
    property bool current: false
    property var rowMeta: null
    readonly property bool isBoolToggle: root.compactDrawer && (root.rowMeta?.isToggle ?? false)
    readonly property bool isToggleOn: root.rowMeta?.toggleOn ?? false
    readonly property real percentRatio: root.compactDrawer ? (root.rowMeta?.percent ?? -1) : -1
    readonly property bool isSlider: root.percentRatio >= 0
    readonly property string description: root.compactDrawer ? (root.rowMeta?.description ?? "") : ""
    readonly property bool isDanger: root.compactDrawer && (root.rowMeta?.isDanger ?? false)
    readonly property bool isPrimaryAction: root.compactDrawer && (root.rowMeta?.isPrimaryAction ?? false)
    readonly property bool isCompactPair: root.compactDrawer && (root.rowMeta?.isCompactPair ?? false)
    readonly property bool hasDesc: root.description.length > 0 && !root.continueCard && !root.isCompactPair
    readonly property real boxHeightPx: root.continueCard ? 96 : (root.compactDrawer ? (root.isCompactPair ? 44 : (root.hasDesc ? 54 : (root.isPrimaryAction ? 52 : (root.current ? 52 : 48)))) : (root.current ? 60 : 56))
    readonly property real boxH: root.boxHeightPx * root.unit
    readonly property real pillRadius: (root.continueCard ? 18 : 14) * root.unit
    readonly property bool showGlow: root.current
    readonly property bool showGlyph: !root.menu && !root.continueCard && (root.current || root.isPrimaryAction) && !root.dimmed && !root.isBoolToggle && !root.isSlider && !root.isCompactPair
    readonly property bool showSteps: !root.menu && !root.continueCard && root.steps && !root.isBoolToggle && !root.isSlider && !root.isCompactPair
    readonly property bool showChevron: !root.menu && !root.continueCard && root.opens && !root.isBoolToggle && !root.isSlider
    readonly property color ink: root.current ? (root.dimmed ? ThemeInk.overAccentMuted : Kit.Tokens.overAccent) : (root.isDanger ? ThemeInk.rose : (root.dimmed ? Kit.Tokens.muted : Kit.Tokens.textStrong))
    readonly property color mutedInk: root.current ? ThemeInk.overAccentMuted : Kit.Tokens.muted
    readonly property real labelLeft: (root.menu ? 56 : (root.isCompactPair ? 14 : (root.showGlyph && !root.isPrimaryAction ? 58 : 18))) * root.unit
    readonly property real valueRight: root.isPrimaryAction ? root.width - 56 * root.unit : (root.isBoolToggle ? root.width - 74 * root.unit : (root.showSteps ? root.width - 44 * root.unit : (root.showChevron ? root.width - (root.isCompactPair ? 30 : 42) * root.unit : root.width - 18 * root.unit)))
    readonly property real maxValuePx: Math.max(56, ((root.valueRight - root.labelLeft) / root.unit - 16) * 0.54)
    readonly property real rightEdge: root.isPrimaryAction ? root.width - 60 * root.unit : (root.isSlider ? sliderTrack.x - 12 * root.unit : (root.isBoolToggle ? togglePill.x - 12 * root.unit : (root.showSteps ? stepPrev.x - 10 * root.unit : (root.value.length > 0 ? valueText.x - 10 * root.unit : (root.showChevron ? chevronMark.x - 10 * root.unit : root.width - 18 * root.unit)))))
    implicitHeight: root.boxH + (root.continueCard ? 14 * root.unit : (root.sectionEnd && !root.compactDrawer ? 14 * root.unit : 0))
    Accessible.role: Accessible.ListItem
    Accessible.name: root.continueCard ? root.continueTitle : root.label
    Kit.Glow {
        objectName: "rowGlow." + root.rowIndex
        visible: root.showGlow
        x: 0
        y: 0
        width: root.width
        height: root.boxH
        radius: root.pillRadius
        color: Kit.Tokens.glowColor
        blur: 32 * root.unit
        spread: 4 * root.unit
        pixelScale: root.pixelScale
    }
    Rectangle {
        objectName: "rowRing." + root.rowIndex
        visible: root.showGlow
        x: -4 * root.unit
        y: -4 * root.unit
        width: root.width + 8 * root.unit
        height: root.boxH + 8 * root.unit
        radius: root.pillRadius + 4 * root.unit
        color: Qt.alpha(Kit.Tokens.accent, 0.16)
    }
    Rectangle {
        objectName: "rowBg." + root.rowIndex
        x: 0
        y: 0
        width: root.width
        height: root.boxH
        radius: root.pillRadius
        color: root.current ? Kit.Tokens.accent : (root.isDanger ? Qt.alpha(ThemeInk.rose, 0.09) : ThemeInk.rowSurface)
        border.width: root.current ? 0 : 1 * root.unit
        border.color: root.isDanger ? Qt.alpha(ThemeInk.rose, 0.45) : ThemeInk.hairline
    }
    Item {
        id: continueGroup
        visible: root.continueCard
        x: 0
        y: 0
        width: root.width
        height: root.boxH
        Rectangle {
            objectName: "continueArt"
            x: 14 * root.unit
            y: 12 * root.unit
            width: 108 * root.unit
            height: 72 * root.unit
            radius: 10 * root.unit
            gradient: Gradient {
                GradientStop { position: 0.0; color: Kit.Tokens.success }
                GradientStop { position: 0.58; color: Kit.Tokens.success }
                GradientStop { position: 0.5801; color: ThemeInk.rose }
                GradientStop { position: 1.0; color: ThemeInk.rose }
            }
            Kit.RoundPicture {
                anchors.fill: parent
                visible: root.continuePicture.length > 0
                source: root.continuePicture
                radius: 10 * root.unit
                crop: true
                pixelScale: root.pixelScale
            }
        }
        Column {
            x: 138 * root.unit
            y: 12 * root.unit
            width: root.width - 154 * root.unit
            spacing: 2 * root.unit
            CardLine {
                objectName: "continueTag"
                unit: root.unit
                boardLine: true
                width: parent.width
                text: Words.continueEntry
                capitalization: Font.AllUppercase
                color: root.current ? Kit.Tokens.overAccent : Kit.Tokens.muted
                size: 13
                weight: Font.Bold
                spacing: 0.14 * 13
            }
            CardLine {
                objectName: "continueTitle"
                unit: root.unit
                boardLine: true
                width: parent.width
                text: root.continueTitle
                color: root.current ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                size: 22
                weight: Font.DemiBold
                elide: Text.ElideRight
            }
            CardLine {
                objectName: "continueSubtitle"
                unit: root.unit
                boardLine: true
                width: parent.width
                text: root.continueSubtitle
                color: root.current ? Kit.Tokens.overAccent : Kit.Tokens.muted
                size: 15
                weight: Font.Normal
                elide: Text.ElideRight
            }
        }
    }
    CardGlyph {
        objectName: "rowGlyph." + root.rowIndex
        visible: root.showGlyph
        unit: root.unit
        x: root.isPrimaryAction ? root.width - height - 14 * root.unit : 12 * root.unit
        y: (root.boxH - height) / 2
        button: Kit.Pad.Accept
        family: root.padFamily
        lead: root.current || root.isPrimaryAction
        side: 32
        leadLetterSize: 15
        leadWeight: Font.DemiBold
        leadFill: root.current ? Kit.Tokens.overAccent : Kit.Tokens.accent
        leadInk: root.current ? Kit.Tokens.accent : Kit.Tokens.overAccent
    }
    Item {
        id: rowIconBox
        objectName: "rowIcon." + root.rowIndex
        visible: root.menu && !root.continueCard && root.icon.length > 0
        readonly property color ink: root.ink
        x: 16 * root.unit
        y: (root.boxH - height) / 2
        width: 24 * root.unit
        height: 24 * root.unit
        Shape {
            width: 24
            height: 24
            scale: parent.width / 24
            transformOrigin: Item.TopLeft
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                fillColor: "transparent"
                strokeColor: rowIconBox.ink
                strokeWidth: 1.7
                capStyle: ShapePath.RoundCap
                joinStyle: ShapePath.RoundJoin
                PathSvg { path: Marks.path(root.icon) }
            }
        }
    }
    FontMetrics {
        id: labelMetrics
        font: labelText.font
    }
    FontMetrics {
        id: valueMetrics
        font: valueText.font
    }
    Text {
        id: labelText
        objectName: "label"
        visible: !root.continueCard
        text: root.label
        color: root.ink
        font.family: Kit.Tokens.faceText
        font.pixelSize: root.isCompactPair ? 16 : (root.compactDrawer ? 17 : 20)
        font.weight: root.current || root.isPrimaryAction ? Font.DemiBold : Font.Medium
        elide: Text.ElideRight
        x: root.labelLeft
        y: root.hasDesc
            ? 9 * root.unit
            : ((root.boxHeightPx - (Math.round(labelMetrics.ascent) + Math.round(labelMetrics.descent))) / 2 + Math.round(labelMetrics.ascent) - labelText.baselineOffset) * root.unit
        width: Math.max(0, (root.rightEdge - root.labelLeft) / root.unit)
        scale: root.unit
        transformOrigin: Item.TopLeft
    }
    CardLine {
        objectName: "rowDesc." + root.rowIndex
        visible: root.hasDesc
        unit: root.unit
        boardLine: true
        x: root.labelLeft
        y: 34 * root.unit
        width: Math.max(0, root.rightEdge - root.labelLeft)
        text: root.description
        color: root.mutedInk
        size: 12.5
        weight: Font.Normal
        elide: Text.ElideRight
    }
    Item {
        id: sliderTrack
        objectName: "rowSlider." + root.rowIndex
        visible: !root.continueCard && root.isSlider
        x: root.width - (root.hasDesc ? 184 : 216) * root.unit
        y: (root.boxH - height) / 2
        width: (root.hasDesc ? 108 : 140) * root.unit
        height: 16 * root.unit
        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width
            height: 6 * root.unit
            radius: 3 * root.unit
            color: root.current ? Qt.alpha(Kit.Tokens.overAccent, 0.25) : ThemeInk.track
        }
        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width * Math.max(0, root.percentRatio)
            height: 6 * root.unit
            radius: 3 * root.unit
            color: root.current ? Kit.Tokens.overAccent : Kit.Tokens.accent
        }
        Rectangle {
            width: 14 * root.unit
            height: 14 * root.unit
            radius: 7 * root.unit
            x: Math.max(0, Math.min(parent.width - width, parent.width * Math.max(0, root.percentRatio) - width / 2))
            anchors.verticalCenter: parent.verticalCenter
            color: root.current ? Kit.Tokens.overAccent : Kit.Tokens.accent
        }
    }
    Rectangle {
        id: togglePill
        objectName: "rowToggle." + root.rowIndex
        visible: !root.continueCard && root.isBoolToggle
        x: root.width - 62 * root.unit
        y: (root.boxH - height) / 2
        width: 46 * root.unit
        height: 24 * root.unit
        radius: 12 * root.unit
        color: root.isToggleOn ? Kit.Tokens.success : (root.current ? Qt.alpha(Kit.Tokens.overAccent, 0.3) : ThemeInk.track)
        Rectangle {
            width: 18 * root.unit
            height: 18 * root.unit
            radius: 9 * root.unit
            x: root.isToggleOn ? parent.width - width - 3 * root.unit : 3 * root.unit
            anchors.verticalCenter: parent.verticalCenter
            color: Kit.Tokens.textStrong
        }
    }
    CardChevron {
        id: stepPrev
        objectName: "rowStepPrev." + root.rowIndex
        visible: root.showSteps
        unit: root.unit
        back: true
        side: 16
        ink: root.ink
        x: valueText.x - 24 * root.unit
        y: (root.boxH - height) / 2
    }
    Text {
        id: valueText
        objectName: "value"
        visible: !root.continueCard && !root.isBoolToggle && root.value.length > 0
        text: root.value
        color: root.current ? Kit.Tokens.overAccent : (root.isSlider ? Kit.Tokens.textStrong : Kit.Tokens.accent)
        font.family: root.isSlider ? Kit.Tokens.faceCode : Kit.Tokens.faceText
        font.pixelSize: root.compactDrawer ? 15 : 17
        font.weight: root.isSlider || root.current ? Font.DemiBold : Font.Normal
        width: Math.min(valueText.implicitWidth, root.maxValuePx)
        elide: Text.ElideRight
        horizontalAlignment: Text.AlignRight
        x: root.valueRight - valueText.width * root.unit
        y: ((root.boxHeightPx - (Math.round(valueMetrics.ascent) + Math.round(valueMetrics.descent))) / 2 + Math.round(valueMetrics.ascent) - valueText.baselineOffset) * root.unit
        scale: root.unit
        transformOrigin: Item.TopLeft
    }
    CardChevron {
        id: stepNext
        objectName: "rowStepNext." + root.rowIndex
        visible: root.showSteps
        unit: root.unit
        side: 16
        ink: root.ink
        x: root.width - 30 * root.unit
        y: (root.boxH - height) / 2
    }
    CardChevron {
        id: chevronMark
        objectName: "rowChevron." + root.rowIndex
        visible: root.showChevron
        unit: root.unit
        side: root.isCompactPair ? 14 : 18
        ink: root.ink
        x: root.width - (root.isCompactPair ? 24 : 32) * root.unit
        y: (root.boxH - height) / 2
    }
    Rectangle {
        objectName: "rowDivider." + root.rowIndex
        visible: !root.continueCard && root.sectionEnd && !root.compactDrawer
        x: 16 * root.unit
        y: root.boxH + 7 * root.unit
        width: root.width - 32 * root.unit
        height: 1 * root.unit
        color: ThemeInk.hairline
    }
}
