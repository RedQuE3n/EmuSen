pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Shared Eclipse scaffold for Scraper (#66), Scrape Status (#67), and Library Manager (#68).
FocusScope {
    id: root
    required property ToolModel tool
    required property int padFamily
    property real pixelScale: 1
    property int battery: -1
    property string clockText: ""
    property bool tableShown: true
    property int screenCode: 0
    property Component asideMediaSlot: null
    property Component asideBottomSlot: null
    property Component markBarSlot: null
    property Component bodySlot: null
    property Component topSlot: null
    property real topSlotHeight: 0
    property bool inputHeld: false
    signal backed()
    readonly property real boardHeight: 1200
    readonly property real unit: Kit.CanvasUnits.designHeight / root.boardHeight
    readonly property bool isCompressed: root.screenCode === 9
    readonly property real effectiveTopH: root.isCompressed ? 88 : root.topSlotHeight
    readonly property real topOffset: (root.topSlot !== null || root.isCompressed) && root.effectiveTopH > 0 ? (root.effectiveTopH + 16) * root.unit : 0
    readonly property bool screenShown: root.screenCode === 0 || root.tool.eclipseScreen === root.screenCode
    readonly property var view: root.screenShown ? root.tool.eclipseState : ({})
    readonly property var aside: root.view?.aside ?? ({})
    readonly property var colSpecs: root.view?.columns ?? null
    readonly property int focusedZone: root.screenShown ? root.tool.eclipseFocusedZone : 1
    readonly property int focusedIndex: root.screenShown ? root.tool.eclipseFocusedIndex : -1
    readonly property int focusedFilterIndex: root.screenShown ? root.tool.eclipseFilterIndex : 0
    readonly property alias controller: frame.controller
    readonly property bool sheetOpen: frame.controller.sheetOpen
    readonly property bool isLibrary: root.screenCode === 4
    readonly property bool isStructuredAside: root.aside?.structured === true

    EclipseListModel {
        id: rowsModel
        rows: root.screenShown ? root.tool.eclipseRowsJson : ""
    }

    component TableHelpGlyph: Item {
        id: tg
        property int button: Kit.Pad.Accept
        property int family: root.padFamily
        property bool lead: false
        property int pair: -1
        readonly property bool drawsPair: tg.button === Kit.Pad.Left || tg.button === Kit.Pad.PageUp
        readonly property bool pairedShoulders: tg.button === Kit.Pad.PageUp && tg.pair >= 0
        readonly property bool named: primaryGlyph.named
        readonly property string word: primaryGlyph.word
        readonly property string letter: primaryGlyph.letter
        readonly property bool filled: primaryGlyph.filled
        readonly property real wordSize: primaryGlyph.wordSize
        readonly property real letterSize: primaryGlyph.letterSize
        readonly property real leadLetterSize: primaryGlyph.leadLetterSize
        readonly property int leadWeight: primaryGlyph.leadWeight
        readonly property real corner: primaryGlyph.corner
        readonly property real inset: primaryGlyph.inset
        implicitWidth: tgRow.implicitWidth
        implicitHeight: tgRow.implicitHeight
        width: implicitWidth
        height: implicitHeight
        Row {
            id: tgRow
            spacing: 5 * root.unit
            CardGlyph {
                id: primaryGlyph
                anchors.verticalCenter: parent.verticalCenter
                unit: root.unit
                button: tg.button
                family: tg.family
                lead: tg.lead
                pair: tg.button === Kit.Pad.Left ? tg.pair : -1
                side: 34
                boxSide: 30
                boxRadius: 9
                boxPadding: 10
                wordSize: 14
                letterSize: 16
                leadLetterSize: 17
                leadWeight: Font.Bold
                padding: 10
                boxMenu: true
                boxOptions: true
                ink: ThemeInk.body
                ring: Kit.Tokens.muted
            }
            CardGlyph {
                anchors.verticalCenter: parent.verticalCenter
                visible: tg.pairedShoulders
                unit: root.unit
                button: tg.pair >= 0 ? tg.pair : Kit.Pad.PageDown
                family: tg.family
                lead: false
                side: 34
                boxSide: 30
                boxRadius: 9
                boxPadding: 10
                wordSize: 14
                letterSize: 16
                padding: 10
                boxMenu: true
                boxOptions: true
                ink: ThemeInk.body
                ring: Kit.Tokens.muted
            }
        }
    }

    Component {
        id: defaultHelpGlyph
        CardGlyph {
            unit: root.unit
            side: 34
            boxSide: 30
            boxRadius: 8
            boxPadding: 10
            wordSize: 15
            padding: 12
            boxMenu: true
            boxOptions: true
            keyPairs: true
            ink: ThemeInk.body
            ring: Kit.Tokens.muted
        }
    }

    Component {
        id: libraryHelpGlyph
        TableHelpGlyph {}
    }

    Binding {
        target: frame.controller
        property: "sheetOpen"
        value: false
        when: root.screenCode > 0 && root.tool.eclipseScreen !== root.screenCode
        restoreMode: Binding.RestoreNone
    }

    Kit.Backdrop {
        objectName: "toolBackdrop"
        anchors.fill: parent
        ground: Kit.Tokens.surface
        pixelScale: root.pixelScale
    }

    EclipseLimbBackdrop {
        anchors.fill: parent
        unit: root.unit
        pixelScale: root.pixelScale
    }

    Kit.Frame {
        id: frame
        objectName: "toolEclipseFrame"
        anchors.fill: parent
        focus: !root.inputHeld
        form: Kit.Forms.BigScreen
        surfaceDrawn: false
        helpShown: false
        padFamily: root.padFamily
        controller.navigationShown: false
        controller.actionLines: root.view?.actionLines ?? ""
        Connections {
            target: frame.controller
            function onBackDeclined() { root.backed() }
            function onActionInvoked(key) { root.tool.eclipseActionKey(key) }
        }
        FocusScope {
            anchors.fill: parent
            focus: true
            Keys.onPressed: (event) => {
                if (event.key === Qt.Key_Up) { root.tool.eclipseNav(0); event.accepted = true }
                else if (event.key === Qt.Key_Down) { root.tool.eclipseNav(1); event.accepted = true }
                else if (event.key === Qt.Key_Left) { root.tool.eclipseNav(2); event.accepted = true }
                else if (event.key === Qt.Key_Right) { root.tool.eclipseNav(3); event.accepted = true }
                else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) { root.tool.eclipseNav(4); event.accepted = true }
                else if (event.key === Qt.Key_PageUp) { root.tool.eclipseNav(5); event.accepted = true }
                else if (event.key === Qt.Key_PageDown) { root.tool.eclipseNav(6); event.accepted = true }
            }
        }
    }

    Item {
        objectName: "toolHeader"
        x: 96 * root.unit
        y: 48 * root.unit
        width: root.width - 192 * root.unit
        height: 64 * root.unit
        Row {
            id: leftHdrRow
            x: 0
            height: 34 * root.unit
            y: (parent.height - height) / 2
            spacing: 28 * root.unit
            Item {
                objectName: "toolMark"
                y: (parent.height - height) / 2
                width: 34 * root.unit
                height: 34 * root.unit
                Shape {
                    width: 34
                    height: 34
                    scale: root.unit
                    transformOrigin: Item.TopLeft
                    preferredRendererType: Shape.CurveRenderer
                    ShapePath {
                        fillColor: Kit.Tokens.accent
                        strokeColor: "transparent"
                        fillRule: ShapePath.OddEvenFill
                        PathSvg { path: Marks.menuCrescent }
                    }
                }
            }
            Row {
                objectName: "toolTrail"
                height: parent.height
                y: (parent.height - height) / 2
                spacing: 14 * root.unit
                Repeater {
                    model: root.view?.trail ?? null
                    Row {
                        id: crumbItem
                        required property var modelData
                        height: leftHdrRow.height
                        spacing: 14 * root.unit
                        CardLine {
                            objectName: crumbItem.modelData.objectName ?? ""
                            y: (crumbItem.height - height) / 2
                            unit: root.unit
                            boardLine: true
                            text: crumbItem.modelData.label ?? ""
                            size: 24
                            weight: crumbItem.modelData.current ? Font.DemiBold : Font.Normal
                            color: crumbItem.modelData.current ? Kit.Tokens.textStrong : Kit.Tokens.muted
                            MouseArea {
                                visible: !crumbItem.modelData.current
                                anchors.fill: parent
                                onClicked: root.backed()
                            }
                        }
                        CardLine {
                            objectName: crumbItem.modelData.slashObjectName ?? ""
                            visible: (crumbItem.modelData.slashObjectName ?? "").length > 0
                            y: (crumbItem.height - height) / 2
                            unit: root.unit
                            boardLine: true
                            text: crumbItem.modelData.slash ?? ""
                            size: 24
                            weight: Font.Normal
                            color: ThemeInk.dim
                        }
                    }
                }
            }
        }
        Rectangle {
            objectName: "statusPill"
            x: parent.width - width
            y: (parent.height - height) / 2
            visible: root.battery >= 0 || root.clockText.length > 0
            height: 56 * root.unit
            width: statusPillRow.implicitWidth + 44 * root.unit
            radius: 28 * root.unit
            color: ThemeInk.glass
            Row {
                id: statusPillRow
                x: 22 * root.unit
                y: 0
                height: parent.height
                spacing: 22 * root.unit
                CardLine {
                    objectName: "battery"
                    visible: root.battery >= 0
                    y: (statusPillRow.height - height) / 2
                    unit: root.unit
                    boardLine: true
                    text: root.battery + (root.view?.percentSuffix ?? "")
                    size: 22
                    weight: Font.Normal
                    color: Kit.Tokens.textStrong
                }
                CardLine {
                    objectName: "clock"
                    visible: root.clockText.length > 0
                    y: (statusPillRow.height - height) / 2
                    unit: root.unit
                    boardLine: true
                    text: root.clockText
                    size: 22
                    weight: Font.DemiBold
                    color: Kit.Tokens.textStrong
                }
            }
        }
    }

    Column {
        objectName: "toolHeading"
        x: 96 * root.unit
        y: 150 * root.unit
        spacing: 10 * root.unit
        CardLine {
            objectName: "toolTitle"
            unit: root.unit
            boardLine: true
            boardLineHeight: 56 * 1.06
            text: root.view?.title ?? ""
            size: 56
            weight: Font.DemiBold
            spacing: -0.56
            color: Kit.Tokens.textStrong
        }
        CardLine {
            objectName: "toolSubtitle"
            visible: (root.view?.subtitle ?? "").length > 0
            width: 1100 * root.unit
            unit: root.unit
            boardLine: true
            boardLineHeight: 22 * 1.45
            text: root.view?.subtitle ?? ""
            size: 22
            weight: Font.Light
            color: ThemeInk.body
            elide: Text.ElideRight
        }
    }

    Loader {
        id: topSlotLoader
        active: root.tableShown && (root.topSlot !== null || root.isCompressed) && root.effectiveTopH > 0
        visible: active
        x: 96 * root.unit
        y: 266 * root.unit
        width: 1728 * root.unit
        height: root.effectiveTopH * root.unit
        sourceComponent: root.isCompressed ? compressedTopSlot : root.topSlot
    }

    Component {
        id: compressedTopSlot
        Column {
            spacing: 8 * root.unit
            Rectangle {
                objectName: "chdTopBar"
                width: parent.width
                height: 44 * root.unit
                radius: 14 * root.unit
                color: Kit.Tokens.surfaceRaised
                border.width: 1 * root.unit
                border.color: ThemeInk.hairline

                Row {
                    anchors.left: parent.left
                    anchors.leftMargin: 10 * root.unit
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 8 * root.unit

                    Rectangle {
                        objectName: "chdCodecToggle"
                        height: 30 * root.unit
                        width: codecTxt.implicitWidth + 20 * root.unit
                        radius: 15 * root.unit
                        color: Kit.Tokens.inputSurface
                        border.width: 1 * root.unit
                        border.color: ThemeInk.pillBorder
                        CardLine {
                            id: codecTxt
                            anchors.centerIn: parent
                            unit: root.unit
                            boardLine: true
                            text: root.view?.codecButtonLabel ?? ""
                            size: 13
                            weight: Font.DemiBold
                            color: Kit.Tokens.textStrong
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.tool.eclipseActCode(5, "")
                        }
                    }

                    Rectangle {
                        objectName: "chdDestToggle"
                        height: 30 * root.unit
                        width: destTxt.implicitWidth + 20 * root.unit
                        radius: 15 * root.unit
                        color: Kit.Tokens.inputSurface
                        border.width: 1 * root.unit
                        border.color: ThemeInk.pillBorder
                        CardLine {
                            id: destTxt
                            anchors.centerIn: parent
                            unit: root.unit
                            boardLine: true
                            text: root.view?.destButtonLabel ?? ""
                            size: 13
                            weight: Font.DemiBold
                            color: Kit.Tokens.textStrong
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.tool.eclipseActCode(6, "")
                        }
                    }

                    Rectangle {
                        objectName: "chdFreeSpaceBadge"
                        height: 28 * root.unit
                        width: fsTxt.implicitWidth + 18 * root.unit
                        radius: 14 * root.unit
                        color: ThemeInk.successFill
                        CardLine {
                            id: fsTxt
                            anchors.centerIn: parent
                            unit: root.unit
                            boardLine: true
                            text: root.view?.freeSpaceLabel ?? ""
                            size: 12
                            weight: Font.DemiBold
                            color: Kit.Tokens.success
                        }
                    }
                }

                Row {
                    anchors.right: parent.right
                    anchors.rightMargin: 10 * root.unit
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 8 * root.unit

                    Rectangle {
                        objectName: "chdVerifyAllBtn"
                        height: 30 * root.unit
                        width: verAllTxt.implicitWidth + 20 * root.unit
                        radius: 15 * root.unit
                        color: Kit.Tokens.inputSurface
                        border.width: 1 * root.unit
                        border.color: ThemeInk.pillBorder
                        CardLine {
                            id: verAllTxt
                            anchors.centerIn: parent
                            unit: root.unit
                            boardLine: true
                            text: root.view?.verifyAllLabel ?? ""
                            size: 13
                            weight: Font.DemiBold
                            color: Kit.Tokens.textStrong
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.tool.eclipseActCode(1, "")
                        }
                    }

                    Rectangle {
                        objectName: "chdConvertQueueBtn"
                        height: 30 * root.unit
                        width: convQtxt.implicitWidth + 22 * root.unit
                        radius: 15 * root.unit
                        color: Kit.Tokens.accent
                        CardLine {
                            id: convQtxt
                            anchors.centerIn: parent
                            unit: root.unit
                            boardLine: true
                            text: root.view?.convertQueueLabel ?? ""
                            size: 13
                            weight: Font.DemiBold
                            color: Kit.Tokens.overAccent
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.tool.eclipseActCode(2, "")
                        }
                    }
                }
            }

            Row {
                objectName: "chdConsoleBar"
                width: parent.width
                height: 32 * root.unit
                spacing: 8 * root.unit
                Repeater {
                    model: root.view?.consoleFilters ?? []
                    Rectangle {
                        id: cPill
                        required property var modelData
                        objectName: cPill.modelData.objectName ?? ""
                        height: 30 * root.unit
                        width: cTxt.implicitWidth + 20 * root.unit
                        radius: 15 * root.unit
                        color: cPill.modelData.active === true ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                        border.width: cPill.modelData.active === true ? 0 : 1 * root.unit
                        border.color: ThemeInk.pillBorder
                        CardLine {
                            id: cTxt
                            anchors.centerIn: parent
                            unit: root.unit
                            boardLine: true
                            text: cPill.modelData.label ?? ""
                            size: 13
                            weight: cPill.modelData.active === true ? Font.DemiBold : Font.Normal
                            color: cPill.modelData.active === true ? Kit.Tokens.overAccent : Kit.Tokens.muted
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: root.tool.eclipseActCode(7, cPill.modelData.key ?? "")
                        }
                    }
                }
            }
        }
    }

    Item {
        visible: root.tableShown
        anchors.fill: parent

        ToolTableEclipseRows {
            anchors.fill: parent
            host: root
            rowsModel: rowsModel
        }

        ToolTableEclipseAside {
            anchors.fill: parent
            host: root
        }

        Rectangle {
            objectName: root.view?.markBarObjectName ?? ""
            x: 96 * root.unit
            y: 1032 * root.unit
            width: root.width - 192 * root.unit
            height: 64 * root.unit
            radius: 20 * root.unit
            color: Kit.Tokens.surfaceRaised
            border.width: 1 * root.unit
            border.color: ThemeInk.hairline
            CardLine {
                objectName: root.view?.markBarTextObjectName ?? ""
                x: 24 * root.unit
                y: (parent.height - height) / 2
                unit: root.unit
                boardLine: true
                text: root.view?.markBarText ?? ""
                size: 21
                weight: Font.Normal
                color: Kit.Tokens.textStrong
            }
            Loader {
                id: markBarLoader
                x: parent.width - width - 24 * root.unit
                y: (parent.height - height) / 2
                active: root.markBarSlot !== null
                visible: active
                sourceComponent: root.markBarSlot
            }
        }
    }

    Loader {
        anchors.fill: parent
        active: !root.tableShown && root.bodySlot !== null
        visible: active
        sourceComponent: root.bodySlot
    }

    Item {
        objectName: root.view?.footerObjectName ?? ""
        x: 96 * root.unit
        y: 1122 * root.unit
        width: root.width - 192 * root.unit
        height: 38 * root.unit
        Kit.HelpBar {
            id: footerHelpBar
            objectName: root.view?.helpObjectName ?? ""
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            controller: frame.controller
            family: root.padFamily
            fitted: true
            ruled: false
            color: "transparent"
            labelColor: ThemeInk.body
            iconColor: Kit.Tokens.muted
            leadStyle: Kit.GlyphStyles.Filled
            leadColor: Kit.Tokens.accent
            entrySpacing: (root.isLibrary ? 24 : 34) * root.unit
            glyphGap: (root.isLibrary ? 9 : 10) * root.unit
            glyphSize: (root.isLibrary ? 34 : 34) * root.unit
            snapped: false
            model: RowsModel {
                rows: root.screenShown ? root.tool.eclipseHelp : ""
            }
            label: Component {
                CardLine {
                    objectName: "helpWords-" + text
                    unit: root.unit
                    boardLine: true
                    size: root.isLibrary ? 19 : 21
                }
            }
            glyph: root.isLibrary ? libraryHelpGlyph : defaultHelpGlyph
        }
        CardLine {
            objectName: root.view?.counterObjectName ?? ""
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            unit: root.unit
            boardLine: true
            text: root.screenShown ? root.tool.eclipseCounter : ""
            size: 21
            weight: Font.Normal
            color: Kit.Tokens.muted
        }
    }
}
