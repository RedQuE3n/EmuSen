pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.App

// Controllers sub-view 1: telemetry strip, player tabs, control mapping table, and visual diagram inspector.
Item {
    id: mappingPane
    required property var host

    // Live Telemetry Strip + Player 1..N Segmented Pill Bar.
    Item {
        id: mappingTopStrip
        visible: mappingPane.host.subIndex === 1
        width: parent.width
        height: 38 * mappingPane.host.px

        Row {
            id: telemetryBar
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            spacing: 10 * mappingPane.host.px

            Rectangle {
                width: connLbl.implicitWidth + 24 * mappingPane.host.px; height: 34 * mappingPane.host.px; radius: 17 * mappingPane.host.px
                color: ThemeInk.rowSurface; border.width: 1 * mappingPane.host.px; border.color: ThemeInk.hairline
                CardLine {
                    id: connLbl; anchors.centerIn: parent; unit: mappingPane.host.px; boardLine: true
                    text: mappingPane.host.ui.connectedPill ?? ""
                    size: 13; color: Kit.Tokens.text
                }
            }
            Rectangle {
                width: prmLbl.implicitWidth + 24 * mappingPane.host.px; height: 34 * mappingPane.host.px; radius: 17 * mappingPane.host.px
                color: ThemeInk.rowSurface; border.width: 1 * mappingPane.host.px; border.color: ThemeInk.hairline
                CardLine { id: prmLbl; anchors.centerIn: parent; unit: mappingPane.host.px; boardLine: true; text: mappingPane.host.ui.promptsPill ?? ""; size: 13; color: ThemeInk.dim }
            }
            Rectangle {
                width: dzLbl.implicitWidth + 24 * mappingPane.host.px; height: 34 * mappingPane.host.px; radius: 17 * mappingPane.host.px
                color: ThemeInk.rowSurface; border.width: 1 * mappingPane.host.px; border.color: ThemeInk.hairline
                CardLine { id: dzLbl; anchors.centerIn: parent; unit: mappingPane.host.px; boardLine: true; text: mappingPane.host.ui.deadzonePill ?? ""; size: 13; color: ThemeInk.dim }
            }
        }

        Row {
            id: ctrlPlayerTabs
            objectName: "ctrlPlayerTabs"
            visible: !mappingPane.host.keysMode && mappingPane.host.playersList.length > 0
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: 6 * mappingPane.host.px

            Repeater {
                model: mappingPane.host.playersList
                Rectangle {
                    id: pTab
                    required property int index
                    required property var modelData
                    objectName: "ctrlPlayerTab." + (pTab.modelData.number ?? pTab.modelData.player ?? (pTab.index + 1))
                    width: pTabLbl.implicitWidth + 24 * mappingPane.host.px
                    height: 34 * mappingPane.host.px
                    radius: 17 * mappingPane.host.px
                    color: pTab.modelData.active === true ? Kit.Tokens.accent : ThemeInk.rowSurface
                    border.width: pTab.modelData.active === true ? 0 : 1 * mappingPane.host.px
                    border.color: ThemeInk.hairline
                    CardLine {
                        id: pTabLbl
                        anchors.centerIn: parent
                        unit: mappingPane.host.px
                        boardLine: true
                        text: mappingPane.host.playersList.length > 4 ? (pTab.modelData.short ?? pTab.modelData.tabLabel ?? "") : (pTab.modelData.tabLabel ?? "")
                        size: 13
                        weight: Font.Bold
                        color: pTab.modelData.active === true ? Kit.Tokens.overAccent : Kit.Tokens.text
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: mappingPane.host.settings.bindingPlayer(pTab.modelData.number ?? pTab.modelData.player ?? 1)
                    }
                }
            }
        }
    }

    // Button & Key Mapping (Center Table + Right Diagram Inspector).
    Row {
        objectName: "ctrlMappingView"
        visible: mappingPane.host.subIndex === 1
        y: 48 * mappingPane.host.px
        width: parent.width
        height: parent.height - 48 * mappingPane.host.px
        spacing: 22 * mappingPane.host.px

        // Center Column: Console Mapping Table + Header Bar.
        Rectangle {
            width: parent.width * 0.60
            height: parent.height
            radius: 20 * mappingPane.host.px
            color: ThemeInk.glass
            border.width: 1 * mappingPane.host.px
            border.color: ThemeInk.hairline

            Column {
                anchors.fill: parent
                anchors.margins: 20 * mappingPane.host.px
                spacing: 14 * mappingPane.host.px

                Item {
                    width: parent.width
                    height: 52 * mappingPane.host.px
                    Column {
                        anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter; spacing: 3 * mappingPane.host.px
                        CardLine { objectName: "ctrlConsoleHeading"; unit: mappingPane.host.px; boardLine: true; text: mappingPane.host.board.console ?? ""; size: 24; weight: Font.Bold; color: Kit.Tokens.text }
                        CardLine { unit: mappingPane.host.px; boardLine: true; text: mappingPane.host.ui.mappingSubline ?? ""; size: 13; color: ThemeInk.dim }
                    }
                    Row {
                        anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; spacing: 8 * mappingPane.host.px

                        // Variant Switch Pills (Genesis 6-btn/3-btn, PS1 DualShock/Digital).
                        Repeater {
                            model: mappingPane.host.variantsList
                            Rectangle {
                                id: vPill
                                required property int index
                                required property var modelData
                                objectName: "ctrlVariant." + vPill.index
                                width: vLbl.implicitWidth + 20 * mappingPane.host.px; height: 34 * mappingPane.host.px; radius: 17 * mappingPane.host.px
                                color: vPill.modelData.active === true ? Kit.Tokens.accent : ThemeInk.rowSurface
                                border.width: vPill.modelData.active === true ? 0 : 1 * mappingPane.host.px; border.color: ThemeInk.hairline
                                CardLine {
                                    id: vLbl; anchors.centerIn: parent; unit: mappingPane.host.px; boardLine: true
                                    text: vPill.modelData.label ?? ""; size: 12; weight: Font.Bold
                                    color: vPill.modelData.active === true ? Kit.Tokens.overAccent : Kit.Tokens.text
                                }
                                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: mappingPane.host.settings.bindingSetVariant(vPill.modelData.key ?? "") }
                            }
                        }

                        Rectangle {
                            objectName: "ctrlWizardBtn"
                            width: wizLbl.implicitWidth + 22 * mappingPane.host.px; height: 34 * mappingPane.host.px; radius: 17 * mappingPane.host.px
                            color: mappingPane.host.wizardActive ? Kit.Tokens.accent : ThemeInk.rowSurface
                            border.width: 1 * mappingPane.host.px; border.color: Kit.Tokens.accent
                            CardLine {
                                id: wizLbl; anchors.centerIn: parent; unit: mappingPane.host.px; boardLine: true
                                text: mappingPane.host.wizardActive ? (mappingPane.host.ui.wizardStop ?? "") : (mappingPane.host.ui.wizardStart ?? "")
                                size: 13; weight: Font.Bold; color: mappingPane.host.wizardActive ? Kit.Tokens.overAccent : Kit.Tokens.text
                            }
                            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: mappingPane.host.settings.bindingStartWizard() }
                        }

                        Rectangle {
                            objectName: "ctrlResetAllBtn"
                            width: rstLbl.implicitWidth + 20 * mappingPane.host.px; height: 34 * mappingPane.host.px; radius: 17 * mappingPane.host.px
                            color: ThemeInk.errorFill; border.width: 1 * mappingPane.host.px; border.color: ThemeInk.error
                            CardLine { id: rstLbl; anchors.centerIn: parent; unit: mappingPane.host.px; boardLine: true; text: mappingPane.host.ui.resetAll ?? ""; size: 13; weight: Font.Bold; color: ThemeInk.error }
                            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: mappingPane.host.settings.bindingResetAll() }
                        }
                    }
                }

                // Mapping Table Column Headers.
                Row {
                    width: parent.width
                    CardLine { width: parent.width * 0.44; unit: mappingPane.host.px; boardLine: true; text: mappingPane.host.ui.colControl ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.dim }
                    CardLine { width: parent.width * 0.34; unit: mappingPane.host.px; boardLine: true; text: mappingPane.host.ui.colInput ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.dim }
                    CardLine { width: parent.width * 0.22; horizontalAlignment: Text.AlignRight; unit: mappingPane.host.px; boardLine: true; text: mappingPane.host.ui.colAction ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.dim }
                }

                // Scrollable Control Bindings Table.
                Flickable {
                    id: mapFlick
                    width: parent.width
                    height: parent.height - 96 * mappingPane.host.px
                    contentHeight: mapCol.height
                    clip: true
                    readonly property int trackedFocus: mappingPane.host.focusIndex
                    readonly property string trackedConsole: mappingPane.host.consoleKey
                    onTrackedConsoleChanged: mapFlick.contentY = 0
                    onTrackedFocusChanged: {
                        const top = mapFlick.trackedFocus * 58 * mappingPane.host.px
                        const bot = top + 52 * mappingPane.host.px
                        const maxY = Math.max(0, mapFlick.contentHeight - mapFlick.height)
                        if (top < mapFlick.contentY) mapFlick.contentY = Math.max(0, top)
                        else if (bot > mapFlick.contentY + mapFlick.height) mapFlick.contentY = Math.min(maxY, bot - mapFlick.height)
                    }

                    Column {
                        id: mapCol
                        width: parent.width
                        spacing: 6 * mappingPane.host.px

                        Repeater {
                            model: mappingPane.host.controlsList
                            Rectangle {
                                id: cRow
                                required property int index
                                required property var modelData
                                objectName: "ctrlRow." + cRow.index
                                width: parent.width
                                height: 52 * mappingPane.host.px
                                radius: 12 * mappingPane.host.px
                                color: cRow.modelData.focused === true ? Kit.Tokens.surfaceRaised : ThemeInk.rowSurface
                                border.width: cRow.modelData.focused === true ? 2 * mappingPane.host.px : 1 * mappingPane.host.px
                                border.color: cRow.modelData.focused === true ? Kit.Tokens.accent : ThemeInk.hairline

                                Row {
                                    anchors.fill: parent
                                    anchors.leftMargin: 14 * mappingPane.host.px
                                    anchors.rightMargin: 14 * mappingPane.host.px

                                    Column {
                                        width: parent.width * 0.44
                                        anchors.verticalCenter: parent.verticalCenter
                                        spacing: 2 * mappingPane.host.px
                                        CardLine { unit: mappingPane.host.px; boardLine: true; text: cRow.modelData.label ?? ""; size: 15; weight: Font.DemiBold; color: Kit.Tokens.text }
                                        CardLine {
                                            unit: mappingPane.host.px; boardLine: true; text: cRow.modelData.group ?? ""
                                            size: 12; color: cRow.modelData.clash === true ? ThemeInk.attention : ThemeInk.dim
                                        }
                                    }

                                    Item {
                                        width: parent.width * 0.34
                                        height: parent.height
                                        Rectangle {
                                            anchors.verticalCenter: parent.verticalCenter
                                            width: bndLbl.implicitWidth + 22 * mappingPane.host.px; height: 32 * mappingPane.host.px; radius: 10 * mappingPane.host.px
                                            color: cRow.modelData.listening === true ? Kit.Tokens.accent : Kit.Tokens.surface
                                            border.width: 1 * mappingPane.host.px; border.color: cRow.modelData.listening === true ? Kit.Tokens.accent : ThemeInk.hairline
                                            CardLine {
                                                id: bndLbl; anchors.centerIn: parent; unit: mappingPane.host.px; boardLine: true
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
                                        spacing: 6 * mappingPane.host.px

                                        Rectangle {
                                            objectName: "ctrlRowReset." + cRow.index
                                            visible: cRow.modelData.bindable === true
                                            width: 58 * mappingPane.host.px; height: 28 * mappingPane.host.px; radius: 14 * mappingPane.host.px
                                            color: Kit.Tokens.surface; border.width: 1 * mappingPane.host.px; border.color: ThemeInk.hairline
                                            CardLine { anchors.centerIn: parent; unit: mappingPane.host.px; boardLine: true; text: mappingPane.host.ui.resetBtn ?? ""; size: 11; color: ThemeInk.dim }
                                            MouseArea {
                                                anchors.fill: parent; cursorShape: Qt.PointingHandCursor
                                                onClicked: {
                                                    mappingPane.host.settings.bindingFocus(cRow.index)
                                                    mappingPane.host.settings.act(mappingPane.host.ui.resetAct ?? "")
                                                }
                                            }
                                        }

                                        Rectangle {
                                            visible: cRow.modelData.bindable === true
                                            width: 68 * mappingPane.host.px; height: 28 * mappingPane.host.px; radius: 14 * mappingPane.host.px
                                            color: Kit.Tokens.accent
                                            CardLine { anchors.centerIn: parent; unit: mappingPane.host.px; boardLine: true; text: mappingPane.host.ui.rebindBtn ?? ""; size: 11; weight: Font.Bold; color: Kit.Tokens.overAccent }
                                            MouseArea {
                                                anchors.fill: parent; cursorShape: Qt.PointingHandCursor
                                                onClicked: {
                                                    mappingPane.host.settings.bindingFocus(cRow.index)
                                                    mappingPane.host.settings.bindingAccept()
                                                }
                                            }
                                        }
                                    }
                                }

                                MouseArea {
                                    anchors.fill: parent
                                    z: -1
                                    onClicked: mappingPane.host.settings.bindingFocus(cRow.index)
                                }
                            }
                        }
                    }
                }
            }
        }

        // Right Column: Visual Console Diagram + Focused Control Inspector.
        Rectangle {
            width: parent.width - parent.width * 0.60 - 22 * mappingPane.host.px
            height: parent.height
            radius: 20 * mappingPane.host.px
            color: ThemeInk.glass
            border.width: 1 * mappingPane.host.px
            border.color: ThemeInk.hairline

            Column {
                anchors.fill: parent
                anchors.margins: 20 * mappingPane.host.px
                spacing: 16 * mappingPane.host.px

                Rectangle {
                    width: parent.width
                    height: 240 * mappingPane.host.px
                    radius: 16 * mappingPane.host.px
                    color: ThemeInk.rowSurface
                    border.width: 1 * mappingPane.host.px
                    border.color: ThemeInk.hairline

                    Image {
                        objectName: "ctrlPadDrawing"
                        anchors.centerIn: parent
                        width: parent.width - 36 * mappingPane.host.px
                        height: parent.height - 36 * mappingPane.host.px
                        source: mappingPane.host.settings.padSvg
                        fillMode: Image.PreserveAspectFit
                        smooth: true
                    }
                }

                CardLine {
                    objectName: "ctrlDetailHeading"
                    width: parent.width
                    unit: mappingPane.host.px
                    text: mappingPane.host.board.detailHeading ?? ""
                    size: 20
                    weight: Font.Bold
                    color: Kit.Tokens.text
                    wrapMode: Text.WordWrap
                }

                CardLine {
                    width: parent.width
                    unit: mappingPane.host.px
                    text: (mappingPane.host.board.detailSubline ?? "").length > 0 ? mappingPane.host.board.detailSubline : (mappingPane.host.board.detailLine2 ?? "")
                    size: 15
                    color: ThemeInk.body
                    wrapMode: Text.WordWrap
                    lineHeight: 1.45
                    lineHeightMode: Text.ProportionalHeight
                }

                CardLine {
                    visible: (mappingPane.host.board.detailConflict ?? "").length > 0
                    width: parent.width
                    unit: mappingPane.host.px
                    text: mappingPane.host.board.detailConflict ?? ""
                    size: 14
                    color: ThemeInk.attention
                    wrapMode: Text.WordWrap
                }

                Rectangle { width: parent.width; height: 1 * mappingPane.host.px; color: ThemeInk.hairline }

                Column {
                    width: parent.width
                    spacing: 8 * mappingPane.host.px
                    Repeater {
                        model: mappingPane.host.board.whole ?? []
                        Row {
                            id: wRow
                            required property var modelData
                            width: parent.width
                            CardLine { width: parent.width * 0.56; unit: mappingPane.host.px; boardLine: true; text: wRow.modelData.name ?? ""; size: 14; color: ThemeInk.dim }
                            CardLine { width: parent.width * 0.44; horizontalAlignment: Text.AlignRight; unit: mappingPane.host.px; boardLine: true; text: wRow.modelData.value ?? ""; size: 14; weight: Font.DemiBold; color: Kit.Tokens.text }
                        }
                    }
                }
            }
        }
    }
}
