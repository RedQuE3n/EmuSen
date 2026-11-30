pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Tool 7: Eclipse 2.0 3-column Memory Cards & Saves workbench.
FocusScope {
    id: outer
    required property SettingsModel settings
    required property int padFamily
    property int battery: -1
    property string clockText: ""
    property bool inputs: true
    focus: true

    Kit.NormalizedCanvas {
        id: canvas
        objectName: "memoryCardsEclipse"
        readonly property SettingsModel settings: outer.settings
        readonly property int padFamily: outer.padFamily
        readonly property int battery: outer.battery
        readonly property string clockText: outer.clockText
        readonly property bool inputs: outer.inputs

    readonly property var meta: canvas.settings.savesMeta ?? ({})
    readonly property var ui: canvas.meta.ui ?? ({})
    readonly property var activeCard: canvas.meta.active ?? ({})
    readonly property var targetCard: canvas.meta.target ?? ({})
    readonly property var cardsList: canvas.meta.cards ?? []
    readonly property var savesList: canvas.activeCard.saves ?? []
    readonly property var filterPills: canvas.meta.filters ?? []
    readonly property string confirmAction: canvas.meta.confirmAction ?? ""
    readonly property real px: Kit.CanvasUnits.designHeight / 1200

    FocusScope {
        id: root
        objectName: "memoryCardsBoard"
        anchors.fill: parent
        focus: true

        readonly property real px: canvas.px
        readonly property real outerMargin: 64 * root.px
        readonly property real leftW: 310 * root.px
        readonly property real rightW: 340 * root.px
        readonly property real colGap: 24 * root.px
        readonly property real centerW: Math.max(460 * root.px, root.width - root.outerMargin * 2 - root.leftW - root.rightW - root.colGap * 2)

        Keys.onEscapePressed: (event) => {
            canvas.settings.savesClose()
            event.accepted = true
        }
        Keys.onBackPressed: (event) => {
            canvas.settings.savesClose()
            event.accepted = true
        }
        Connections {
            target: Kit.PadRouter
            enabled: canvas.inputs && canvas.settings.savesShown
            function onPressed(button, repeat, jump) { canvas.settings.savesPadButton(button, repeat) }
        }
        Timer {
            interval: 16
            repeat: true
            running: canvas.inputs && canvas.settings.savesShown && Kit.PadRouter.clockRunning && Kit.PadRouter.pending
            onTriggered: Kit.PadRouter.pump()
        }

        Rectangle {
            anchors.fill: parent
            color: Kit.Tokens.surface
        }

        EclipseLimbBackdrop {
            objectName: "memoryCardsBackdrop"
            anchors.fill: parent
            unit: root.px
            pixelScale: canvas.unit
            accentOverride: ThemeInk.success
        }

        // Top Header: Breadcrumb & Status
        Item {
            id: header
            x: root.outerMargin
            y: 36 * root.px
            width: root.width - root.outerMargin * 2
            height: 60 * root.px

            Row {
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                spacing: 14 * root.px

                Rectangle {
                    width: 40 * root.px
                    height: 40 * root.px
                    radius: 20 * root.px
                    color: Qt.rgba(1, 1, 1, 0.06)
                    border.width: 1 * root.px
                    border.color: ThemeInk.hairline
                    Kit.PadGlyph {
                        anchors.centerIn: parent
                        width: 20 * root.px
                        height: 20 * root.px
                        family: canvas.padFamily
                        button: Kit.Pad.Back
                        ink: Kit.Tokens.text
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: canvas.settings.savesClose()
                    }
                }

                CardLine {
                    anchors.verticalCenter: parent.verticalCenter
                    unit: root.px
                    boardLine: true
                    text: canvas.ui.crumbSettings ?? ""
                    size: 18
                    color: ThemeInk.dim
                }
                CardLine { anchors.verticalCenter: parent.verticalCenter; unit: root.px; boardLine: true; text: canvas.ui.crumbSlash ?? ""; size: 18; color: ThemeInk.dim }
                CardLine { anchors.verticalCenter: parent.verticalCenter; unit: root.px; boardLine: true; text: canvas.ui.crumbTools ?? ""; size: 18; color: ThemeInk.dim }
                CardLine { anchors.verticalCenter: parent.verticalCenter; unit: root.px; boardLine: true; text: canvas.ui.crumbSlash ?? ""; size: 18; color: ThemeInk.dim }
                CardLine {
                    objectName: "savesHeading"
                    anchors.verticalCenter: parent.verticalCenter
                    unit: root.px
                    boardLine: true
                    text: canvas.ui.crumbTitle ?? ""
                    size: 26
                    weight: Font.Bold
                    color: Kit.Tokens.text
                }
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

        // System Filter Pills + Top Actions Bar
        Item {
            id: filterBar
            x: root.outerMargin
            y: 112 * root.px
            width: root.width - root.outerMargin * 2
            height: 48 * root.px

            Row {
                objectName: "savesFilterPills"
                anchors.left: parent.left
                anchors.verticalCenter: parent.verticalCenter
                spacing: 10 * root.px

                Repeater {
                    model: canvas.filterPills
                    Rectangle {
                        id: fPill
                        required property int index
                        required property var modelData
                        objectName: "savesFilter." + fPill.index
                        width: fWords.implicitWidth + 28 * root.px
                        height: 36 * root.px
                        radius: 18 * root.px
                        color: fPill.modelData.active === true ? Kit.Tokens.accent : ThemeInk.rowSurface
                        border.width: fPill.modelData.active === true ? 0 : 1 * root.px
                        border.color: ThemeInk.hairline

                        CardLine {
                            id: fWords
                            anchors.centerIn: parent
                            unit: root.px
                            boardLine: true
                            text: fPill.modelData.label ?? ""
                            size: 15
                            weight: fPill.modelData.active === true ? Font.Bold : Font.DemiBold
                            color: fPill.modelData.active === true ? Kit.Tokens.overAccent : Kit.Tokens.text
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: canvas.settings.savesSetFilter(fPill.modelData.key ?? "")
                        }
                    }
                }

                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: planWords.implicitWidth + 20 * root.px
                    height: 30 * root.px
                    radius: 15 * root.px
                    color: Qt.rgba(1, 1, 1, 0.05)
                    border.width: 1 * root.px
                    border.color: ThemeInk.hairline
                    CardLine {
                        id: planWords
                        anchors.centerIn: parent
                        unit: root.px
                        boardLine: true
                        text: canvas.ui.plannedBadge ?? ""
                        size: 13
                        color: ThemeInk.dim
                    }
                }
            }

            Row {
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                spacing: 10 * root.px

                Rectangle {
                    objectName: "savesImportBtn"
                    width: impWords.implicitWidth + 24 * root.px
                    height: 38 * root.px
                    radius: 19 * root.px
                    color: ThemeInk.rowSurface
                    border.width: 1 * root.px
                    border.color: ThemeInk.hairline
                    CardLine { id: impWords; anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.importPerGame ?? ""; size: 14; weight: Font.DemiBold; color: Kit.Tokens.text }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.savesImportPerGame() }
                }

                Rectangle {
                    objectName: "savesNewCardBtn"
                    width: newWords.implicitWidth + 26 * root.px
                    height: 38 * root.px
                    radius: 19 * root.px
                    color: Kit.Tokens.accent
                    CardLine { id: newWords; anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.newCard ?? ""; size: 15; weight: Font.Bold; color: Kit.Tokens.overAccent }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.savesNewCard() }
                }
            }
        }

        // Main 3-Column Workbench
        Row {
            x: root.outerMargin
            y: 176 * root.px
            width: root.width - root.outerMargin * 2
            height: root.height - y - 48 * root.px
            spacing: root.colGap

            // COLUMN 1: Active Ports + Virtual Card Drawer
            Rectangle {
                id: colLeft
                objectName: "savesColDrawer"
                width: root.leftW
                height: parent.height
                radius: 20 * root.px
                color: ThemeInk.glass
                border.width: 1 * root.px
                border.color: ThemeInk.hairline

                Column {
                    anchors.fill: parent
                    anchors.margins: 18 * root.px
                    spacing: 14 * root.px

                    CardLine {
                        unit: root.px
                        boardLine: true
                        text: canvas.ui.activePortsHeading ?? ""
                        size: 13
                        weight: Font.Bold
                        color: ThemeInk.dim
                    }

                    Rectangle {
                        width: parent.width
                        height: 86 * root.px
                        radius: 14 * root.px
                        color: ThemeInk.rowSurface
                        border.width: 1 * root.px
                        border.color: ThemeInk.hairline

                        Column {
                            anchors.fill: parent
                            anchors.margins: 12 * root.px
                            spacing: 8 * root.px
                            Row {
                                width: parent.width
                                CardLine { width: parent.width * 0.45; unit: root.px; boardLine: true; text: canvas.ui.port1Label ?? ""; size: 14; color: ThemeInk.dim }
                                CardLine { width: parent.width * 0.55; horizontalAlignment: Text.AlignRight; elide: Text.ElideRight; unit: root.px; boardLine: true; text: canvas.meta.port1 ?? ""; size: 14; weight: Font.Bold; color: Kit.Tokens.accent }
                            }
                            Rectangle { width: parent.width; height: 1 * root.px; color: ThemeInk.hairline }
                            Row {
                                width: parent.width
                                CardLine { width: parent.width * 0.45; unit: root.px; boardLine: true; text: canvas.ui.port2Label ?? ""; size: 14; color: ThemeInk.dim }
                                CardLine { width: parent.width * 0.55; horizontalAlignment: Text.AlignRight; elide: Text.ElideRight; unit: root.px; boardLine: true; text: canvas.meta.port2 ?? ""; size: 14; weight: Font.DemiBold; color: Kit.Tokens.text }
                            }
                        }
                    }

                    CardLine {
                        unit: root.px
                        boardLine: true
                        text: canvas.ui.drawerHeading ?? ""
                        size: 13
                        weight: Font.Bold
                        color: ThemeInk.dim
                    }

                    Flickable {
                        width: parent.width
                        height: parent.height - 170 * root.px
                        contentHeight: drawerCol.height
                        clip: true

                        Column {
                            id: drawerCol
                            width: parent.width
                            spacing: 8 * root.px

                            Repeater {
                                model: canvas.cardsList
                                Rectangle {
                                    id: cTile
                                    required property int index
                                    required property var modelData
                                    objectName: "savesCardTile." + cTile.index
                                    width: parent.width
                                    height: 66 * root.px
                                    radius: 14 * root.px
                                    color: cTile.modelData.selected === true ? Kit.Tokens.surfaceRaised : ThemeInk.rowSurface
                                    border.width: cTile.modelData.selected === true ? 2 * root.px : 1 * root.px
                                    border.color: cTile.modelData.selected === true ? Kit.Tokens.accent : ThemeInk.hairline

                                    Column {
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.verticalCenter: parent.verticalCenter
                                        anchors.margins: 12 * root.px
                                        spacing: 4 * root.px

                                        CardLine {
                                            width: parent.width
                                            elide: Text.ElideRight
                                            unit: root.px
                                            boardLine: true
                                            text: cTile.modelData.name ?? ""
                                            size: 15
                                            weight: Font.DemiBold
                                            color: Kit.Tokens.text
                                        }
                                        CardLine {
                                            width: parent.width
                                            elide: Text.ElideRight
                                            unit: root.px
                                            boardLine: true
                                            text: cTile.modelData.metaLine ?? ""
                                            size: 12
                                            color: ThemeInk.dim
                                        }
                                    }

                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: canvas.settings.savesSelectCard(cTile.modelData.path ?? "")
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // COLUMN 2: Active Card Inspector + PS1 15-Block Map + Save Entries
            Rectangle {
                id: colCenter
                objectName: "savesColInspector"
                width: root.centerW
                height: parent.height
                radius: 20 * root.px
                color: ThemeInk.glass
                border.width: 1 * root.px
                border.color: ThemeInk.hairline

                Column {
                    anchors.fill: parent
                    anchors.margins: 22 * root.px
                    spacing: 16 * root.px

                    // Active Card Header
                    Item {
                        width: parent.width
                        height: 58 * root.px

                        Column {
                            anchors.left: parent.left
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 4 * root.px
                            CardLine {
                                objectName: "savesActiveCardName"
                                unit: root.px
                                boardLine: true
                                text: canvas.activeCard.name ?? ""
                                size: 24
                                weight: Font.Bold
                                color: Kit.Tokens.text
                            }
                            CardLine {
                                unit: root.px
                                boardLine: true
                                text: canvas.activeCard.metaLine ?? ""
                                size: 14
                                color: ThemeInk.dim
                            }
                        }

                        Row {
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 8 * root.px

                            Rectangle {
                                visible: (canvas.activeCard.heldLabel ?? "").length > 0
                                width: lckLbl.implicitWidth + 18 * root.px
                                height: 28 * root.px
                                radius: 14 * root.px
                                color: ThemeInk.attentionFill
                                CardLine { id: lckLbl; anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.activeCard.heldLabel ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.attention }
                            }

                            Rectangle {
                                objectName: "savesModeCycleBtn"
                                width: modeLbl.implicitWidth + 22 * root.px
                                height: 34 * root.px
                                radius: 17 * root.px
                                color: ThemeInk.rowSurface
                                border.width: 1 * root.px
                                border.color: ThemeInk.hairline
                                CardLine { id: modeLbl; anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.activeCard.modeButtonLabel ?? ""; size: 13; weight: Font.DemiBold; color: Kit.Tokens.text }
                                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.savesCycleMode() }
                            }
                        }
                    }

                    // PS1 15-Block Visual Occupancy Map
                    Rectangle {
                        objectName: "savesPs1BlockMap"
                        visible: canvas.activeCard.isPs1 === true
                        width: parent.width
                        height: 112 * root.px
                        radius: 16 * root.px
                        color: ThemeInk.rowSurface
                        border.width: 1 * root.px
                        border.color: ThemeInk.hairline

                        Column {
                            anchors.fill: parent
                            anchors.margins: 14 * root.px
                            spacing: 10 * root.px

                            Item {
                                width: parent.width
                                height: 20 * root.px
                                CardLine {
                                    anchors.left: parent.left
                                    anchors.verticalCenter: parent.verticalCenter
                                    unit: root.px
                                    boardLine: true
                                    text: canvas.activeCard.ps1MapHeading ?? ""
                                    size: 12
                                    weight: Font.Bold
                                    color: ThemeInk.dim
                                }
                                Row {
                                    anchors.right: parent.right
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 10 * root.px
                                    CardLine {
                                        visible: canvas.activeCard.blockMapPlanned === true
                                        unit: root.px
                                        boardLine: true
                                        text: canvas.ui.visualGridPlanned ?? ""
                                        size: 12
                                        color: ThemeInk.dim
                                    }
                                    CardLine { unit: root.px; boardLine: true; text: canvas.activeCard.ps1UsedLine ?? ""; size: 12; color: Kit.Tokens.accent }
                                    CardLine { unit: root.px; boardLine: true; text: canvas.activeCard.ps1FreeLine ?? ""; size: 12; color: ThemeInk.dim }
                                }
                            }

                            Row {
                                width: parent.width
                                spacing: 6 * root.px
                                Repeater {
                                    model: 15
                                    Rectangle {
                                        id: blk
                                        required property int index
                                        readonly property bool used: blk.index < (canvas.activeCard.used ?? 0)
                                        objectName: "ps1Block." + blk.index
                                        width: (parent.width - 14 * 6 * root.px) / 15
                                        height: 52 * root.px
                                        radius: 8 * root.px
                                        color: blk.used ? Qt.alpha(Kit.Tokens.accent, 0.30) : Qt.rgba(1, 1, 1, 0.04)
                                        border.width: 1 * root.px
                                        border.color: blk.used ? Kit.Tokens.accent : ThemeInk.hairline

                                        CardLine {
                                            anchors.centerIn: parent
                                            unit: root.px
                                            boardLine: true
                                            text: "" + (blk.index + 1)
                                            size: 14
                                            weight: blk.used ? Font.Bold : Font.Normal
                                            color: blk.used ? Kit.Tokens.text : ThemeInk.dim
                                        }
                                    }
                                }
                            }
                        }
                    }

                    // Inline Destructive Confirmation Banner
                    Rectangle {
                        objectName: "savesConfirmBanner"
                        visible: canvas.confirmAction.length > 0
                        width: parent.width
                        height: 56 * root.px
                        radius: 14 * root.px
                        color: ThemeInk.errorFill
                        border.width: 1 * root.px
                        border.color: ThemeInk.error

                        Row {
                            anchors.fill: parent
                            anchors.margins: 12 * root.px
                            spacing: 12 * root.px
                            CardLine {
                                width: parent.width - 210 * root.px
                                anchors.verticalCenter: parent.verticalCenter
                                unit: root.px
                                text: canvas.activeCard.confirmPrompt ?? ""
                                size: 14
                                weight: Font.DemiBold
                                color: ThemeInk.error
                                wrapMode: Text.WordWrap
                            }
                            Rectangle {
                                objectName: "savesConfirmCancel"
                                anchors.verticalCenter: parent.verticalCenter
                                width: 84 * root.px
                                height: 32 * root.px
                                radius: 16 * root.px
                                color: ThemeInk.rowSurface
                                CardLine { anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.cancelLabel ?? ""; size: 13; color: Kit.Tokens.text }
                                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.savesConfirm(false) }
                            }
                            Rectangle {
                                objectName: "savesConfirmAccept"
                                anchors.verticalCenter: parent.verticalCenter
                                width: 86 * root.px
                                height: 32 * root.px
                                radius: 16 * root.px
                                color: ThemeInk.error
                                CardLine { anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.confirmLabel ?? ""; size: 13; weight: Font.Bold; color: Kit.Tokens.overAccent }
                                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.savesConfirm(true) }
                            }
                        }
                    }

                    // Saves List
                    Flickable {
                        width: parent.width
                        height: parent.height - (canvas.activeCard.isPs1 === true ? 210 * root.px : 84 * root.px) - (canvas.confirmAction.length > 0 ? 72 * root.px : 0)
                        contentHeight: savesCol.height
                        clip: true

                        Column {
                            id: savesCol
                            width: parent.width
                            spacing: 8 * root.px

                            Rectangle {
                                visible: canvas.savesList.length === 0
                                width: parent.width
                                height: 96 * root.px
                                radius: 14 * root.px
                                color: ThemeInk.rowSurface
                                border.width: 1 * root.px
                                border.color: ThemeInk.hairline
                                CardLine {
                                    anchors.centerIn: parent
                                    unit: root.px
                                    boardLine: true
                                    text: canvas.ui.blankCardMsg ?? ""
                                    size: 16
                                    color: ThemeInk.dim
                                }
                            }

                            Repeater {
                                model: canvas.savesList
                                Rectangle {
                                    id: svRow
                                    required property int index
                                    required property var modelData
                                    objectName: "savesEntry." + svRow.index
                                    width: parent.width
                                    height: 66 * root.px
                                    radius: 14 * root.px
                                    color: ThemeInk.rowSurface
                                    border.width: 1 * root.px
                                    border.color: ThemeInk.hairline

                                    Rectangle {
                                        x: 14 * root.px
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: 36 * root.px
                                        height: 36 * root.px
                                        radius: 10 * root.px
                                        color: Qt.rgba(1, 1, 1, 0.06)
                                        CardLine {
                                            anchors.centerIn: parent
                                            unit: root.px
                                            boardLine: true
                                            text: "" + (svRow.modelData.units ?? 1)
                                            size: 14
                                            weight: Font.Bold
                                            color: svRow.modelData.damaged === true ? ThemeInk.error : Kit.Tokens.accent
                                        }
                                    }

                                    Column {
                                        anchors.left: parent.left
                                        anchors.leftMargin: 62 * root.px
                                        anchors.right: svActions.left
                                        anchors.rightMargin: 12 * root.px
                                        anchors.verticalCenter: parent.verticalCenter
                                        spacing: 3 * root.px
                                        CardLine { width: parent.width; elide: Text.ElideRight; unit: root.px; boardLine: true; text: svRow.modelData.title ?? ""; size: 16; weight: Font.DemiBold; color: Kit.Tokens.text }
                                        CardLine {
                                            width: parent.width
                                            elide: Text.ElideRight
                                            unit: root.px
                                            boardLine: true
                                            text: svRow.modelData.metaLine ?? ""
                                            size: 12
                                            color: ThemeInk.dim
                                        }
                                    }

                                    Row {
                                        id: svActions
                                        anchors.right: parent.right
                                        anchors.rightMargin: 12 * root.px
                                        anchors.verticalCenter: parent.verticalCenter
                                        spacing: 6 * root.px

                                        Rectangle {
                                            visible: canvas.targetCard.present === true
                                            width: 72 * root.px; height: 30 * root.px; radius: 15 * root.px
                                            color: Kit.Tokens.surfaceRaised; border.width: 1 * root.px; border.color: ThemeInk.hairline
                                            CardLine { anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.copyLabel ?? ""; size: 12; weight: Font.Bold; color: Kit.Tokens.text }
                                            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.savesTransfer(svRow.modelData.id ?? "", false) }
                                        }
                                        Rectangle {
                                            visible: canvas.targetCard.present === true
                                            width: 72 * root.px; height: 30 * root.px; radius: 15 * root.px
                                            color: Kit.Tokens.surfaceRaised; border.width: 1 * root.px; border.color: ThemeInk.hairline
                                            CardLine { anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.moveLabel ?? ""; size: 12; weight: Font.Bold; color: Kit.Tokens.text }
                                            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.savesTransfer(svRow.modelData.id ?? "", true) }
                                        }
                                        Rectangle {
                                            width: 48 * root.px; height: 30 * root.px; radius: 15 * root.px
                                            color: ThemeInk.errorFill; border.width: 1 * root.px; border.color: ThemeInk.error
                                            CardLine { anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.delLabel ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.error }
                                            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.savesAskDelete(svRow.modelData.id ?? "") }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // COLUMN 3: Target Card Transfer Bay + Card Management
            Rectangle {
                id: colRight
                objectName: "savesColTransfer"
                width: root.rightW
                height: parent.height
                radius: 20 * root.px
                color: ThemeInk.glass
                border.width: 1 * root.px
                border.color: ThemeInk.hairline

                Column {
                    anchors.fill: parent
                    anchors.margins: 20 * root.px
                    spacing: 14 * root.px

                    CardLine {
                        unit: root.px
                        boardLine: true
                        text: canvas.ui.transferHeading ?? ""
                        size: 13
                        weight: Font.Bold
                        color: ThemeInk.dim
                    }

                    Rectangle {
                        objectName: "savesTargetBay"
                        visible: canvas.targetCard.present === true
                        width: parent.width
                        height: 150 * root.px
                        radius: 16 * root.px
                        color: ThemeInk.rowSurface
                        border.width: 1 * root.px
                        border.color: ThemeInk.hairline

                        Column {
                            anchors.fill: parent
                            anchors.margins: 14 * root.px
                            spacing: 8 * root.px
                            Row {
                                width: parent.width
                                CardLine { width: parent.width - 96 * root.px; elide: Text.ElideRight; unit: root.px; boardLine: true; text: canvas.targetCard.name ?? ""; size: 16; weight: Font.Bold; color: Kit.Tokens.text }
                                Rectangle {
                                    width: 90 * root.px; height: 22 * root.px; radius: 11 * root.px; color: ThemeInk.successFill
                                    CardLine { anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.readyTarget ?? ""; size: 11; weight: Font.Bold; color: ThemeInk.success }
                                }
                            }
                            CardLine { unit: root.px; boardLine: true; text: canvas.targetCard.freeLine ?? ""; size: 13; color: ThemeInk.dim }
                            CardLine { unit: root.px; boardLine: true; text: canvas.targetCard.savesLine ?? ""; size: 13; color: ThemeInk.dim }
                            Rectangle {
                                objectName: "savesCycleTargetBtn"
                                width: parent.width; height: 34 * root.px; radius: 17 * root.px
                                color: Kit.Tokens.surfaceRaised; border.width: 1 * root.px; border.color: ThemeInk.hairline
                                CardLine { anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.cycleTargetLabel ?? ""; size: 13; weight: Font.DemiBold; color: Kit.Tokens.text }
                                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.savesCycleTarget() }
                            }
                        }
                    }

                    Rectangle {
                        visible: canvas.targetCard.present !== true
                        width: parent.width
                        height: 92 * root.px
                        radius: 16 * root.px
                        color: ThemeInk.rowSurface
                        border.width: 1 * root.px
                        border.color: ThemeInk.hairline
                        CardLine {
                            anchors.fill: parent
                            anchors.margins: 14 * root.px
                            unit: root.px
                            text: canvas.activeCard.emptyTargetHint ?? ""
                            size: 13
                            color: ThemeInk.dim
                            wrapMode: Text.WordWrap
                        }
                    }

                    Rectangle { width: parent.width; height: 1 * root.px; color: ThemeInk.hairline }

                    CardLine { unit: root.px; boardLine: true; text: canvas.ui.cardMgmtHeading ?? ""; size: 13; weight: Font.Bold; color: ThemeInk.dim }

                    Rectangle {
                        objectName: "savesPortAssignBtn"
                        width: parent.width
                        height: 44 * root.px
                        radius: 12 * root.px
                        color: ThemeInk.rowSurface
                        border.width: 1 * root.px
                        border.color: ThemeInk.hairline
                        Row {
                            anchors.fill: parent; anchors.margins: 12 * root.px
                            CardLine { width: parent.width * 0.5; anchors.verticalCenter: parent.verticalCenter; unit: root.px; boardLine: true; text: canvas.ui.portAssignLabel ?? ""; size: 14; color: Kit.Tokens.text }
                            CardLine { width: parent.width * 0.5; horizontalAlignment: Text.AlignRight; anchors.verticalCenter: parent.verticalCenter; unit: root.px; boardLine: true; text: canvas.activeCard.portButtonLabel ?? ""; size: 13; weight: Font.Bold; color: Kit.Tokens.accent }
                        }
                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.savesCyclePort() }
                    }

                    Rectangle {
                        objectName: "savesDuplicateBtn"
                        width: parent.width
                        height: 44 * root.px
                        radius: 12 * root.px
                        color: ThemeInk.rowSurface
                        border.width: 1 * root.px
                        border.color: ThemeInk.hairline
                        CardLine { anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.duplicateLabel ?? ""; size: 14; weight: Font.DemiBold; color: Kit.Tokens.text }
                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.savesDuplicateCard() }
                    }

                    Rectangle {
                        objectName: "savesFormatBtn"
                        width: parent.width
                        height: 44 * root.px
                        radius: 12 * root.px
                        color: ThemeInk.errorFill
                        border.width: 1 * root.px
                        border.color: ThemeInk.error
                        CardLine { anchors.centerIn: parent; unit: root.px; boardLine: true; text: canvas.ui.formatLabel ?? ""; size: 14; weight: Font.DemiBold; color: ThemeInk.error }
                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: canvas.settings.savesAskFormat() }
                    }

                    CardLine {
                        visible: (canvas.meta.notice ?? "").length > 0
                        width: parent.width
                        unit: root.px
                        text: canvas.meta.notice ?? ""
                        size: 13
                        color: Kit.Tokens.accent
                        wrapMode: Text.WordWrap
                    }
                }
            }
        }
    }
    }
}
