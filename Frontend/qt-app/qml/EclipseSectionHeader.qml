pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Global 4-tab Eclipse header bar matching Nav.qml + Status.qml parity for host-drawn Eclipse screens.
Item {
    id: root
    required property real unit
    required property var navSections
    property int battery: -1
    property string clockText: ""
    property int padFamily: Kit.Families.Xbox
    property int controllers: 0
    property string padText: ""
    property bool toolAttention: false
    property bool scraping: false
    property string scrapeText: ""
    property bool searchable: true
    property bool quickMenu: true
    signal sectionSelected(string key)
    signal searchRequested()
    signal quickMenuRequested()
    signal scraperRequested()

    readonly property string lbLabel: lbGlyph.letter.length > 0 ? lbGlyph.letter : lbGlyph.name.toUpperCase()
    readonly property string rbLabel: rbGlyph.letter.length > 0 ? rbGlyph.letter : rbGlyph.name.toUpperCase()
    readonly property string selectLabel: selectGlyph.letter.length > 0 ? selectGlyph.letter : selectGlyph.name
    readonly property string padLabel: root.padText.length > 0 ? root.padText : (root.controllers > 0 ? Words.positionLine(0, root.controllers) : "")

    x: 96 * root.unit
    y: 48 * root.unit
    width: parent ? parent.width - 192 * root.unit : 0
    height: 64 * root.unit

    Kit.PadGlyph {
        id: lbGlyph
        visible: false
        family: root.padFamily
        button: Kit.Pad.PageUp
    }
    Kit.PadGlyph {
        id: rbGlyph
        visible: false
        family: root.padFamily
        button: Kit.Pad.PageDown
    }
    Kit.PadGlyph {
        id: selectGlyph
        visible: false
        family: root.padFamily
        button: Kit.Pad.Options
    }

    Rectangle {
        objectName: "headerPill"
        visible: ThemeInk.isLight
        x: -16 * root.unit
        y: (root.height - height) / 2
        width: leftRow.width + 36 * root.unit
        height: 54 * root.unit
        radius: height / 2
        color: ThemeInk.glassStrong
        border.width: root.unit
        border.color: ThemeInk.hairline
    }

    Row {
        id: leftRow
        anchors.left: parent.left
        height: root.height
        spacing: 46 * root.unit

        Row {
            height: root.height
            spacing: 13 * root.unit

            Item {
                objectName: "mark"
                width: 34 * root.unit
                height: 34 * root.unit
                y: (parent.height - height) / 2
                Shape {
                    width: 34
                    height: 34
                    scale: root.unit
                    transformOrigin: Item.TopLeft
                    preferredRendererType: Shape.CurveRenderer
                    ShapePath {
                        fillColor: Kit.Tokens.coronaColor
                        strokeColor: "transparent"
                        fillRule: ShapePath.OddEvenFill
                        PathSvg { path: Marks.menuCrescent }
                    }
                }
            }

            CardLine {
                objectName: "wordmark"
                y: (parent.height - height) / 2
                unit: root.unit
                boardLine: true
                text: Words.name
                size: 24
                weight: Font.DemiBold
                spacing: 24 * 0.02
                color: Kit.Tokens.text
            }
        }

        Row {
            objectName: "nav"
            y: (parent.height - height) / 2
            spacing: 34 * root.unit

            Repeater {
                id: navRepeater
                model: root.navSections
                Item {
                    id: tab
                    required property int index
                    required property var modelData
                    readonly property bool active: tab.modelData.active === true
                    readonly property bool showAttention: tab.index === navRepeater.count - 1 && (root.toolAttention || tab.modelData.attention === true)
                    objectName: tab.modelData.itemName ?? ""
                    width: navText.width + (tab.showAttention ? 13 * root.unit : 0)
                    height: navText.height + 13 * root.unit
                    y: (parent.height - height) / 2

                    HoverHandler {
                        id: tabHover
                        cursorShape: Qt.PointingHandCursor
                    }

                    CardLine {
                        id: navText
                        objectName: tab.modelData.wordsName ?? ""
                        unit: root.unit
                        boardLine: true
                        text: tab.modelData.name ?? ""
                        size: 22
                        weight: tab.active ? Font.DemiBold : Font.Normal
                        color: tab.active ? Kit.Tokens.textStrong : (tabHover.hovered ? Kit.Tokens.text : Kit.Tokens.muted)
                    }

                    Rectangle {
                        objectName: "toolAttnDot"
                        visible: tab.showAttention
                        x: navText.width + 6 * root.unit
                        y: (navText.height - height) / 2
                        width: 7 * root.unit
                        height: 7 * root.unit
                        radius: width / 2
                        color: Kit.Tokens.attention
                    }

                    Rectangle {
                        objectName: tab.modelData.underlineName ?? ""
                        visible: tab.active
                        y: navText.height + 10 * root.unit
                        width: tab.width
                        height: 3 * root.unit
                        radius: 2 * root.unit
                        color: Kit.Tokens.accent
                    }

                    TapHandler {
                        onTapped: root.sectionSelected(tab.modelData.key ?? "")
                    }
                }
            }

            Rectangle {
                objectName: "navHint"
                visible: root.lbLabel.length > 0 && root.rbLabel.length > 0
                y: Math.max(0, (parent.height - height) / 2 - 4 * root.unit)
                width: hintRow.width + 20 * root.unit
                height: hintRow.height + 8 * root.unit
                radius: height / 2
                color: ThemeInk.glassPill
                border.width: root.unit
                border.color: ThemeInk.hairline

                Row {
                    id: hintRow
                    anchors.centerIn: parent
                    spacing: 5 * root.unit

                    CardLine {
                        unit: root.unit
                        boardLine: true
                        text: root.lbLabel
                        size: 12
                        weight: Font.Bold
                        color: Kit.Tokens.muted
                    }

                    Item {
                        y: (parent.height - height) / 2
                        width: 6 * root.unit
                        height: 12 * root.unit
                        Shape {
                            width: 6
                            height: 12
                            scale: root.unit
                            transformOrigin: Item.TopLeft
                            preferredRendererType: Shape.CurveRenderer
                            ShapePath {
                                fillColor: "transparent"
                                strokeColor: Kit.Tokens.muted
                                strokeWidth: 1.5
                                capStyle: ShapePath.RoundCap
                                PathMove { x: 5; y: 1.5 }
                                PathLine { x: 1; y: 10.5 }
                            }
                        }
                    }

                    CardLine {
                        unit: root.unit
                        boardLine: true
                        text: root.rbLabel
                        size: 12
                        weight: Font.Bold
                        color: Kit.Tokens.muted
                    }
                }
            }
        }
    }

    Rectangle {
        objectName: "headerStatus"
        anchors.right: parent.right
        y: (root.height - height) / 2
        width: statusRow.width + 28 * root.unit
        height: 52 * root.unit
        radius: height / 2
        color: ThemeInk.glassStrong
        border.width: root.unit
        border.color: ThemeInk.hairline

        Row {
            id: statusRow
            x: 10 * root.unit
            height: parent.height
            spacing: 14 * root.unit

            Rectangle {
                objectName: "scrapePill"
                visible: root.scraping && root.scrapeText.length > 0
                y: (parent.height - height) / 2
                width: scrapeContent.width + 24 * root.unit
                height: 32 * root.unit
                radius: height / 2
                color: ThemeInk.attentionFill
                border.width: 1.5 * root.unit
                border.color: ThemeInk.coronaSoft

                HoverHandler {
                    cursorShape: Qt.PointingHandCursor
                }

                Row {
                    id: scrapeContent
                    anchors.centerIn: parent
                    spacing: 7 * root.unit

                    Rectangle {
                        y: (parent.height - height) / 2
                        width: 7 * root.unit
                        height: 7 * root.unit
                        radius: width / 2
                        color: Kit.Tokens.coronaColor
                    }

                    CardLine {
                        y: (parent.height - height) / 2
                        unit: root.unit
                        boardLine: true
                        text: root.scrapeText
                        size: 12
                        weight: Font.Bold
                        color: Kit.Tokens.coronaColor
                    }
                }

                TapHandler {
                    onTapped: root.scraperRequested()
                }
            }

            Rectangle {
                objectName: "search"
                visible: root.searchable
                y: (parent.height - height) / 2
                width: searchContent.width + 24 * root.unit
                height: 36 * root.unit
                radius: height / 2
                color: ThemeInk.glassPill
                border.width: root.unit
                border.color: searchHover.hovered ? Kit.Tokens.coronaColor : ThemeInk.hairline

                HoverHandler {
                    id: searchHover
                    cursorShape: Qt.PointingHandCursor
                }

                Row {
                    id: searchContent
                    anchors.centerIn: parent
                    spacing: 9 * root.unit

                    Item {
                        objectName: "searchIcon"
                        y: (parent.height - height) / 2
                        width: 16 * root.unit
                        height: 16 * root.unit
                        Shape {
                            width: 24
                            height: 24
                            scale: parent.width / 24
                            transformOrigin: Item.TopLeft
                            preferredRendererType: Shape.CurveRenderer
                            ShapePath {
                                fillColor: "transparent"
                                strokeColor: Kit.Tokens.text
                                strokeWidth: 2.2
                                capStyle: ShapePath.RoundCap
                                PathAngleArc {
                                    centerX: 11
                                    centerY: 11
                                    radiusX: 7
                                    radiusY: 7
                                    sweepAngle: 360
                                }
                                PathMove { x: 16.5; y: 16.5 }
                                PathLine { x: 21; y: 21 }
                            }
                        }
                    }

                    CardLine {
                        y: (parent.height - height) / 2
                        unit: root.unit
                        boardLine: true
                        text: Words.search
                        size: 15
                        weight: Font.Normal
                        color: Kit.Tokens.text
                    }

                    Rectangle {
                        objectName: "searchKbd"
                        visible: root.selectLabel.length > 0
                        y: (parent.height - height) / 2
                        width: kbdRow.width + 12 * root.unit
                        height: kbdRow.height + 4 * root.unit
                        radius: 6 * root.unit
                        color: ThemeInk.rowSurface

                        Row {
                            id: kbdRow
                            anchors.centerIn: parent
                            spacing: 4 * root.unit

                            CardLine {
                                unit: root.unit
                                boardLine: true
                                text: root.selectLabel
                                size: 11
                                weight: Font.Bold
                                color: Kit.Tokens.muted
                            }

                            Item {
                                y: (parent.height - height) / 2
                                width: 5 * root.unit
                                height: 11 * root.unit
                                Shape {
                                    width: 5
                                    height: 11
                                    scale: root.unit
                                    transformOrigin: Item.TopLeft
                                    preferredRendererType: Shape.CurveRenderer
                                    ShapePath {
                                        fillColor: "transparent"
                                        strokeColor: Kit.Tokens.muted
                                        strokeWidth: 1.4
                                        capStyle: ShapePath.RoundCap
                                        PathMove { x: 4; y: 1.5 }
                                        PathLine { x: 1; y: 9.5 }
                                    }
                                }
                            }
                        }
                    }
                }

                TapHandler {
                    onTapped: root.searchRequested()
                }
            }

            Rectangle {
                objectName: "padPill"
                visible: root.quickMenu
                y: (parent.height - height) / 2
                width: padContent.width + 22 * root.unit
                height: 32 * root.unit
                radius: height / 2
                color: ThemeInk.glassPill
                border.width: root.unit
                border.color: padHover.hovered ? Kit.Tokens.coronaColor : ThemeInk.hairline

                HoverHandler {
                    id: padHover
                    cursorShape: Qt.PointingHandCursor
                }

                Row {
                    id: padContent
                    anchors.centerIn: parent
                    spacing: 7 * root.unit

                    Rectangle {
                        objectName: "padDot"
                        y: (parent.height - height) / 2
                        width: 8 * root.unit
                        height: 8 * root.unit
                        radius: width / 2
                        color: root.controllers > 0 ? Kit.Tokens.success : Kit.Tokens.coronaColor
                    }

                    Item {
                        id: padGlyphItem
                        readonly property color strokeInk: padHover.hovered ? Kit.Tokens.text : Kit.Tokens.muted
                        y: (parent.height - height) / 2
                        width: 17 * root.unit
                        height: 17 * root.unit
                        Shape {
                            width: 24
                            height: 24
                            scale: parent.width / 24
                            transformOrigin: Item.TopLeft
                            preferredRendererType: Shape.CurveRenderer
                            ShapePath {
                                fillColor: "transparent"
                                strokeColor: padGlyphItem.strokeInk
                                strokeWidth: 1.8
                                joinStyle: ShapePath.RoundJoin
                                PathMove { x: 6; y: 8 }
                                PathLine { x: 18; y: 8 }
                                PathQuad { x: 21.5; y: 11.5; controlX: 21; controlY: 8 }
                                PathLine { x: 20.5; y: 16.5 }
                                PathQuad { x: 17.6; y: 18.3; controlX: 20; controlY: 18.6 }
                                PathLine { x: 15; y: 16 }
                                PathLine { x: 9; y: 16 }
                                PathLine { x: 6.4; y: 18.3 }
                                PathQuad { x: 3.5; y: 16.5; controlX: 4; controlY: 18.6 }
                                PathLine { x: 2.5; y: 11.5 }
                                PathQuad { x: 6; y: 8; controlX: 3; controlY: 8 }
                            }
                            ShapePath {
                                fillColor: "transparent"
                                strokeColor: padGlyphItem.strokeInk
                                strokeWidth: 1.6
                                capStyle: ShapePath.RoundCap
                                PathMove { x: 7.5; y: 10.8 }
                                PathLine { x: 7.5; y: 13.8 }
                                PathMove { x: 6; y: 12.3 }
                                PathLine { x: 9; y: 12.3 }
                            }
                            ShapePath {
                                fillColor: padGlyphItem.strokeInk
                                strokeColor: "transparent"
                                PathAngleArc { centerX: 15.6; centerY: 11.4; radiusX: 1; radiusY: 1; sweepAngle: 360 }
                                PathAngleArc { centerX: 17.8; centerY: 13.2; radiusX: 1; radiusY: 1; sweepAngle: 360 }
                            }
                        }
                    }

                    CardLine {
                        objectName: "padLabel"
                        visible: root.padLabel.length > 0
                        y: (parent.height - height) / 2
                        unit: root.unit
                        boardLine: true
                        text: root.padLabel
                        size: 13
                        weight: Font.Normal
                        color: padHover.hovered ? Kit.Tokens.text : Kit.Tokens.muted
                    }
                }

                TapHandler {
                    onTapped: root.quickMenuRequested()
                }
            }

            Row {
                objectName: "battery"
                visible: root.battery >= 0
                y: (parent.height - height) / 2
                spacing: 7 * root.unit

                Item {
                    objectName: "batteryIcon"
                    y: (parent.height - height) / 2
                    width: 26 * root.unit
                    height: 16 * root.unit

                    Rectangle {
                        width: 22 * root.unit
                        height: 16 * root.unit
                        radius: 4 * root.unit
                        color: "transparent"
                        border.color: Kit.Tokens.text
                        border.width: 1.8 * root.unit
                    }

                    Rectangle {
                        x: 3.5 * root.unit
                        y: 3.5 * root.unit
                        width: Math.round(15 * Math.min(Math.max(root.battery, 0), 100) / 100) * root.unit
                        height: 9 * root.unit
                        radius: 2 * root.unit
                        color: Kit.Tokens.text
                    }

                    Rectangle {
                        x: 23.5 * root.unit
                        y: 5 * root.unit
                        width: 2.5 * root.unit
                        height: 6 * root.unit
                        radius: 1 * root.unit
                        color: Kit.Tokens.text
                    }
                }

                CardLine {
                    y: (parent.height - height) / 2
                    unit: root.unit
                    boardLine: true
                    text: root.battery >= 0 ? Words.percent(root.battery) : ""
                    size: 15
                    weight: Font.Normal
                    color: Kit.Tokens.text
                }
            }

            CardLine {
                objectName: "clock"
                visible: root.clockText.length > 0
                y: (parent.height - height) / 2
                unit: root.unit
                boardLine: true
                text: root.clockText
                size: 18
                weight: Font.DemiBold
                color: Kit.Tokens.text
            }
        }
    }
}
