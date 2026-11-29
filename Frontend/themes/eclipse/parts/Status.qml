pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Theme

// Right-hand header status pill: optional live scrape badge, Search trigger, pad seat Quick Menu trigger, battery, and clock.
Item {
    id: root
    required property real unit
    required property var controller
    property bool searchable: true
    property bool quickMenu: true
    property bool glass: true
    property bool battery: false
    property bool batteryPicture: false
    property color glassColor: "transparent"
    property real tall: 52
    property real pad: 14
    property real gap: 14
    property real size: 18
    property real pixelScale: 1
    readonly property Item search: searchButton
    property Item below: null
    readonly property string selectLabel: selectGlyph.letter.length > 0 ? selectGlyph.letter : selectGlyph.name
    readonly property string padLabel: {
        if (Device.controllers <= 0)
            return Words.desktopNoControllers;
        const raw = Words.statusLine(Device.controllers, "");
        const cut = raw.indexOf(Words.between);
        return cut > 1 ? raw.slice(0, cut - 1) : raw;
    }
    readonly property var runningTool: {
        void scrapeTracker.revision;
        void Tools.busy;
        void Tools.count;
        for (let i = 0; i < scrapeWatch.count; i++) {
            const row = scrapeWatch.itemAt(i) as ScrapeEntry;
            if (row && row.running)
                return row;
        }
        return null;
    }
    readonly property bool scrapingActive: root.runningTool !== null
    readonly property string scrapeKey: root.runningTool ? root.runningTool.key : ""
    readonly property string scrapeName: root.runningTool ? root.runningTool.name : ""
    readonly property string scrapeBadge: root.runningTool ? root.runningTool.badge : ""
    width: statusRow.width + (root.glass ? 28 * root.unit : 2 * root.pad * root.unit)
    height: root.tall * root.unit
    Ink {
        id: ink
    }
    PadGlyph {
        id: selectGlyph
        visible: false
        family: Device.family
        button: PadGlyph.Options
    }
    Item {
        id: scrapeTracker
        visible: false
        property int revision: 0
        component ScrapeEntry: Item {
            required property string key
            required property string name
            required property string badge
            required property bool running
            onRunningChanged: scrapeTracker.revision++
            onBadgeChanged: scrapeTracker.revision++
        }
        Repeater {
            id: scrapeWatch
            model: Tools.entries
            delegate: ScrapeEntry {}
        }
    }
    Rectangle {
        objectName: "status"
        anchors.fill: parent
        visible: root.glass
        radius: height / 2
        color: root.glassColor
        border.width: root.unit
        border.color: ink.isLight ? Tokens.border : Qt.rgba(1, 1, 1, 0.14)
    }
    Row {
        id: statusRow
        x: root.glass ? 10 * root.unit : root.pad * root.unit
        height: root.height
        spacing: root.gap * root.unit
        Rectangle {
            id: scrapePill
            objectName: "scrapePill"
            visible: root.scrapingActive
            y: (statusRow.height - height) / 2
            width: scrapeRow.width + 24 * root.unit
            height: 32 * root.unit
            radius: height / 2
            color: scrapeHover.hovered ? Qt.rgba(Tokens.coronaColor.r, Tokens.coronaColor.g, Tokens.coronaColor.b, 0.24) : Qt.rgba(Tokens.coronaColor.r, Tokens.coronaColor.g, Tokens.coronaColor.b, 0.14)
            border.width: 1.5 * root.unit
            border.color: Qt.rgba(Tokens.coronaColor.r, Tokens.coronaColor.g, Tokens.coronaColor.b, 0.45)
            HoverHandler {
                id: scrapeHover
                cursorShape: Qt.PointingHandCursor
            }
            Row {
                id: scrapeRow
                anchors.centerIn: parent
                spacing: 6 * root.unit
                Rectangle {
                    y: (parent.height - height) / 2
                    width: 7 * root.unit
                    height: 7 * root.unit
                    radius: width / 2
                    color: Tokens.coronaColor
                }
                Line {
                    y: (parent.height - height) / 2
                    unit: root.unit
                    text: root.scrapeName
                    color: Tokens.coronaColor
                    size: 12
                    weight: Font.Bold
                }
                Line {
                    visible: root.scrapeBadge.length > 0
                    y: (parent.height - height) / 2
                    unit: root.unit
                    text: Words.between
                    color: Tokens.coronaColor
                    size: 12
                    weight: Font.Bold
                }
                Line {
                    visible: root.scrapeBadge.length > 0
                    y: (parent.height - height) / 2
                    unit: root.unit
                    text: root.scrapeBadge
                    color: Tokens.coronaColor
                    size: 12
                    weight: Font.Bold
                }
            }
            TapHandler {
                onTapped: {
                    if (root.scrapeKey.length > 0)
                        Actions.openPlace(root.scrapeKey);
                }
            }
        }
        Walkable {
            id: searchButton
            objectName: "search"
            controller: root.controller
            visible: root.searchable
            y: (statusRow.height - height) / 2
            width: searchRow.width + 24 * root.unit
            height: 36 * root.unit
            Accessible.name: Words.search
            onActivated: Actions.search()
            KeyNavigation.down: root.below
            HoverHandler {
                id: searchHover
                cursorShape: Qt.PointingHandCursor
            }
            Rectangle {
                anchors.fill: parent
                radius: height / 2
                color: ink.isLight ? Qt.rgba(43 / 255, 29 / 255, 63 / 255, 0.06) : Qt.rgba(1, 1, 1, 0.06)
                border.width: root.unit
                border.color: (searchHover.hovered || searchButton.activeFocus) ? Tokens.coronaColor : (ink.isLight ? Tokens.border : Qt.rgba(1, 1, 1, 0.14))
            }
            FocusRing {
                anchors.fill: parent
                radius: height / 2
                pixelScale: root.pixelScale
                visible: searchButton.activeFocus
            }
            Row {
                id: searchRow
                anchors.centerIn: parent
                spacing: 9 * root.unit
                Item {
                    id: icon
                    objectName: "searchIcon"
                    readonly property color ink: Tokens.text
                    y: (parent.height - height) / 2
                    width: 16 * root.unit
                    height: width
                    Shape {
                        readonly property real box: 24
                        width: 24
                        height: 24
                        scale: parent.width / 24
                        transformOrigin: Item.TopLeft
                        preferredRendererType: Shape.CurveRenderer
                        ShapePath {
                            fillColor: "transparent"
                            strokeColor: icon.ink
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
                Line {
                    objectName: "searchLabel"
                    y: (parent.height - height) / 2
                    unit: root.unit
                    text: Words.search
                    color: Tokens.text
                    size: 15
                }
                Rectangle {
                    id: searchKbd
                    objectName: "searchKbd"
                    visible: root.selectLabel.length > 0
                    y: (parent.height - height) / 2
                    width: searchKbdRow.width + 12 * root.unit
                    height: searchKbdRow.height + 4 * root.unit
                    radius: 6 * root.unit
                    color: ink.isLight ? Qt.rgba(43 / 255, 29 / 255, 63 / 255, 0.10) : Qt.rgba(1, 1, 1, 0.08)
                    Row {
                        id: searchKbdRow
                        anchors.centerIn: parent
                        spacing: 4 * root.unit
                        Line {
                            unit: root.unit
                            text: root.selectLabel
                            color: Tokens.muted
                            size: 11
                            weight: Font.Bold
                        }
                        Line {
                            unit: root.unit
                            text: Words.crumb
                            color: Tokens.muted
                            size: 11
                            weight: Font.Bold
                        }
                    }
                }
            }
        }
        Walkable {
            id: padButton
            objectName: "padPill"
            controller: root.controller
            visible: root.quickMenu
            y: (statusRow.height - height) / 2
            width: padRow.width + 22 * root.unit
            height: 32 * root.unit
            Accessible.name: root.padLabel
            onActivated: Actions.openHomeCard()
            KeyNavigation.down: root.below
            HoverHandler {
                id: padHover
                cursorShape: Qt.PointingHandCursor
            }
            Rectangle {
                anchors.fill: parent
                radius: height / 2
                color: ink.isLight ? Qt.rgba(43 / 255, 29 / 255, 63 / 255, 0.06) : Qt.rgba(1, 1, 1, 0.04)
                border.width: root.unit
                border.color: (padHover.hovered || padButton.activeFocus) ? Tokens.coronaColor : (ink.isLight ? Tokens.border : Qt.rgba(1, 1, 1, 0.14))
            }
            FocusRing {
                anchors.fill: parent
                radius: height / 2
                pixelScale: root.pixelScale
                visible: padButton.activeFocus
            }
            Row {
                id: padRow
                anchors.centerIn: parent
                spacing: 7 * root.unit
                Rectangle {
                    objectName: "padDot"
                    y: (parent.height - height) / 2
                    width: 8 * root.unit
                    height: 8 * root.unit
                    radius: width / 2
                    color: Device.controllers > 0 ? Tokens.success : Tokens.coronaColor
                }
                Item {
                    id: padIcon
                    readonly property color strokeInk: (padHover.hovered || padButton.activeFocus) ? Tokens.text : Tokens.muted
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
                            strokeColor: padIcon.strokeInk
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
                            strokeColor: padIcon.strokeInk
                            strokeWidth: 1.6
                            capStyle: ShapePath.RoundCap
                            PathMove { x: 7.5; y: 10.8 }
                            PathLine { x: 7.5; y: 13.8 }
                            PathMove { x: 6; y: 12.3 }
                            PathLine { x: 9; y: 12.3 }
                        }
                        ShapePath {
                            fillColor: padIcon.strokeInk
                            strokeColor: "transparent"
                            PathAngleArc { centerX: 15.6; centerY: 11.4; radiusX: 1; radiusY: 1; sweepAngle: 360 }
                            PathAngleArc { centerX: 17.8; centerY: 13.2; radiusX: 1; radiusY: 1; sweepAngle: 360 }
                        }
                    }
                }
                Line {
                    objectName: "padLabel"
                    y: (parent.height - height) / 2
                    unit: root.unit
                    text: root.padLabel
                    color: (padHover.hovered || padButton.activeFocus) ? Tokens.text : Tokens.muted
                    size: 13
                }
            }
        }
        Loader {
            id: charge
            active: root.battery && Words.percent(Device.battery).length > 0
            visible: active
            y: (statusRow.height - height) / 2
            sourceComponent: root.batteryPicture ? pictured : level
        }
        Line {
            id: clock
            objectName: "clock"
            y: (statusRow.height - height) / 2
            unit: root.unit
            text: Device.shortTime
            color: Tokens.text
            size: root.size
            weight: Font.DemiBold
        }
    }
    Component {
        id: level
        Line {
            objectName: "battery"
            unit: root.unit
            text: Words.percent(Device.battery)
            color: Tokens.text
            size: 16
        }
    }
    Component {
        id: pictured
        Item {
            id: battery
            objectName: "battery"
            width: batteryLevel.x + batteryLevel.width
            height: Math.max(batteryIcon.height, batteryLevel.height)
            Item {
                id: batteryIcon
                objectName: "batteryIcon"
                readonly property color ink: Tokens.text
                y: (battery.height - height) / 2
                width: 26 * root.unit
                height: 16 * root.unit
                Rectangle {
                    objectName: "batteryBody"
                    readonly property color ink: batteryIcon.ink
                    width: 22 * root.unit
                    height: 16 * root.unit
                    radius: 4 * root.unit
                    color: "transparent"
                    border.color: ink
                    border.width: 1.8 * root.unit
                }
                Rectangle {
                    objectName: "batteryCharge"
                    x: 3.5 * root.unit
                    y: 3.5 * root.unit
                    width: Math.round(15 * Math.min(Device.battery, 100) / 100) * root.unit
                    height: 9 * root.unit
                    radius: 2 * root.unit
                    color: batteryIcon.ink
                }
                Rectangle {
                    objectName: "batteryNub"
                    x: 23.5 * root.unit
                    y: 5 * root.unit
                    width: 2.5 * root.unit
                    height: 6 * root.unit
                    radius: 1 * root.unit
                    color: batteryIcon.ink
                }
            }
            Line {
                id: batteryLevel
                objectName: "batteryLevel"
                unit: root.unit
                x: batteryIcon.width + 7 * root.unit
                y: (battery.height - height) / 2
                text: Words.percent(Device.battery)
                color: Tokens.text
                size: 15
            }
        }
    }
}
