pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Full-screen categorized Eclipse 2.0 Core Settings screen with live/console scope and hint inspector.
Kit.NormalizedCanvas {
    id: canvas
    objectName: "coreSettingsEclipseCanvas"
    required property CoreSettingsModel coreSettings
    required property int padFamily
    required property int battery
    required property string clockText
    required property bool splashShown

    readonly property real boardHeight: 1200
    readonly property real boardUnit: Kit.CanvasUnits.designHeight / canvas.boardHeight
    readonly property var labels: JSON.parse(canvas.coreSettings.labelsJson)
    readonly property var categories: JSON.parse(canvas.coreSettings.categoriesJson)
    readonly property var rows: JSON.parse(canvas.coreSettings.rowsJson)
    readonly property var focusedRow: JSON.parse(canvas.coreSettings.focusedRowJson)
    readonly property bool hasFocusedRow: (canvas.focusedRow?.key ?? "").length > 0

    readonly property real outerPadX: 56 * canvas.boardUnit
    readonly property real contentW: Math.max(400 * canvas.boardUnit, canvas.width - canvas.outerPadX * 2)
    readonly property real bodyTopY: 138 * canvas.boardUnit
    readonly property real bodyH: Math.max(240 * canvas.boardUnit, canvas.height - canvas.bodyTopY - 94 * canvas.boardUnit)
    readonly property real paneGap: 18 * canvas.boardUnit
    readonly property real leftPaneW: Math.round(canvas.contentW * 0.21)
    readonly property real rightPaneW: Math.round(canvas.contentW * 0.34)
    readonly property real midPaneW: Math.max(220 * canvas.boardUnit, canvas.contentW - canvas.leftPaneW - canvas.rightPaneW - canvas.paneGap * 2)

    readonly property int focusedRowIdx: canvas.coreSettings.focusedRowIndex
    readonly property int activeCatIdx: canvas.coreSettings.activeCategoryIndex
    signal focusActive()
    onFocusActive: mainFocus.forceActiveFocus()
    onVisibleChanged: if (canvas.visible && !canvas.splashShown) mainFocus.forceActiveFocus()
    onFocusedRowIdxChanged: if (canvas.focusedRowIdx >= 0 && canvas.focusedRowIdx < rowsList.count) rowsList.positionViewAtIndex(canvas.focusedRowIdx, ListView.Contain)
    onActiveCatIdxChanged: if (canvas.activeCatIdx >= 0 && canvas.activeCatIdx < categoryList.count) categoryList.positionViewAtIndex(canvas.activeCatIdx, ListView.Contain)

    Kit.Frame {
        id: frame
        objectName: "coreSettingsEclipseFrame"
        anchors.fill: parent
        focus: !canvas.splashShown && canvas.visible
        form: Kit.Forms.BigScreen
        surfaceDrawn: false
        helpShown: false
        padFamily: canvas.padFamily
        controller.navigationShown: false
        controller.actionLines: canvas.coreSettings.actionLines

        Connections {
            target: frame.controller
            function onBackDeclined() { canvas.coreSettings.close() }
            function onActionInvoked(key) { canvas.coreSettings.handleAction(key) }
        }

        FocusScope {
            id: mainFocus
            x: -frame.safeX
            y: -frame.safeY
            width: canvas.width
            height: canvas.height
            focus: true
            Keys.onPressed: (event) => event.accepted = canvas.coreSettings.handleKey(event.key, event.modifiers)

            Rectangle {
                anchors.fill: parent
                color: Kit.Tokens.surface
            }

            Kit.Backdrop {
                objectName: "coreOptsBackdrop"
                anchors.fill: parent
                pixelScale: canvas.unit
            }

            EclipseLimbBackdrop {
                anchors.fill: parent
                unit: canvas.boardUnit
                pixelScale: canvas.unit
            }

            Rectangle {
                anchors.fill: parent
                color: Qt.alpha(Kit.Tokens.surface, 0.54)
            }

            // Top header bar: eyebrow, planet/core identity, title, console/scope badges, and clock.
            Item {
                id: headerBar
                objectName: "coreOptsHeader"
                x: canvas.outerPadX
                y: 36 * canvas.boardUnit
                width: canvas.contentW
                height: 86 * canvas.boardUnit

                CardLine {
                    objectName: "coreOptsEyebrow"
                    x: 0
                    y: 0
                    unit: canvas.boardUnit
                    boardLine: true
                    text: canvas.coreSettings.eyebrow
                    size: 13
                    weight: Font.Bold
                    spacing: 1.6
                    color: Kit.Tokens.accent
                }

                Row {
                    x: 0
                    y: 26 * canvas.boardUnit
                    height: 52 * canvas.boardUnit
                    spacing: 14 * canvas.boardUnit

                    CardPlanet {
                        anchors.verticalCenter: parent.verticalCenter
                        unit: canvas.boardUnit
                        planet: canvas.coreSettings.planet
                        side: 30
                        pixelScale: canvas.unit
                    }

                    CoreSymbol {
                        visible: !canvas.coreSettings.isLibretro && resolvedMark.length > 0
                        anchors.verticalCenter: parent.verticalCenter
                        name: canvas.coreSettings.coreName
                        libretro: canvas.coreSettings.isLibretro
                        unit: canvas.boardUnit
                        side: 24
                        fallbackInk: Kit.Tokens.muted
                        cut: Kit.Tokens.surface
                    }

                    CardLine {
                        objectName: "coreOptsTitle"
                        anchors.verticalCenter: parent.verticalCenter
                        unit: canvas.boardUnit
                        boardLine: true
                        text: canvas.coreSettings.headerTitle
                        size: 28
                        weight: Font.DemiBold
                        color: Kit.Tokens.textStrong
                    }

                    Rectangle {
                        objectName: "coreOptsConsolePill"
                        visible: canvas.coreSettings.consoleName.length > 0
                        anchors.verticalCenter: parent.verticalCenter
                        height: 32 * canvas.boardUnit
                        width: consolePillText.implicitWidth + 24 * canvas.boardUnit
                        radius: 16 * canvas.boardUnit
                        color: Kit.Tokens.inputSurface
                        border.width: 1 * canvas.boardUnit
                        border.color: ThemeInk.hairline
                        CardLine {
                            id: consolePillText
                            anchors.centerIn: parent
                            unit: canvas.boardUnit
                            boardLine: true
                            text: canvas.coreSettings.consoleName
                            size: 14
                            weight: Font.DemiBold
                            color: Kit.Tokens.text
                        }
                    }

                    Rectangle {
                        objectName: "coreOptsScopePill"
                        anchors.verticalCenter: parent.verticalCenter
                        height: 32 * canvas.boardUnit
                        width: scopePillText.implicitWidth + 26 * canvas.boardUnit
                        radius: 16 * canvas.boardUnit
                        color: canvas.coreSettings.scopeIsGame ? Qt.alpha(Kit.Tokens.accent, 0.22) : Kit.Tokens.inputSurface
                        border.width: 1 * canvas.boardUnit
                        border.color: canvas.coreSettings.scopeIsGame ? Kit.Tokens.accent : ThemeInk.pillBorder
                        CardLine {
                            id: scopePillText
                            anchors.centerIn: parent
                            unit: canvas.boardUnit
                            boardLine: true
                            text: canvas.coreSettings.scopeLabel
                            size: 14
                            weight: Font.Bold
                            color: canvas.coreSettings.scopeIsGame ? Kit.Tokens.accent : ThemeInk.body
                        }
                        MouseArea {
                            anchors.fill: parent
                            enabled: canvas.coreSettings.canToggleScope
                            cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
                            onClicked: canvas.coreSettings.toggleScope()
                        }
                    }
                }

                CardLine {
                    objectName: "coreOptsStatus"
                    anchors.right: parent.right
                    y: 36 * canvas.boardUnit
                    unit: canvas.boardUnit
                    boardLine: true
                    text: Words.statusClock(canvas.battery, canvas.clockText)
                    size: 18
                    weight: Font.Normal
                    color: ThemeInk.body
                }
            }

            // Three-column body: category rail, option list, and hint/choices inspector.
            Item {
                id: bodyRow
                x: canvas.outerPadX
                y: canvas.bodyTopY
                width: canvas.contentW
                height: canvas.bodyH

                // Left pane: category rail.
                Rectangle {
                    id: categoryPane
                    objectName: "coreOptsCategoryPane"
                    x: 0
                    y: 0
                    width: canvas.leftPaneW
                    height: parent.height
                    radius: 20 * canvas.boardUnit
                    color: ThemeInk.glass
                    border.width: (canvas.coreSettings.focusZone === 0 ? 2 : 1) * canvas.boardUnit
                    border.color: canvas.coreSettings.focusZone === 0 ? Kit.Tokens.accent : ThemeInk.hairline

                    Item {
                        x: 18 * canvas.boardUnit
                        y: 16 * canvas.boardUnit
                        width: parent.width - 36 * canvas.boardUnit
                        height: 28 * canvas.boardUnit
                        CardLine {
                            anchors.left: parent.left
                            anchors.verticalCenter: parent.verticalCenter
                            unit: canvas.boardUnit
                            boardLine: true
                            text: canvas.labels.categories ?? ""
                            size: 12
                            weight: Font.Bold
                            spacing: 1.4
                            color: Kit.Tokens.muted
                        }
                        CardLine {
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            unit: canvas.boardUnit
                            boardLine: true
                            text: canvas.labels.lbRb ?? ""
                            size: 12
                            weight: Font.DemiBold
                            color: ThemeInk.dim
                        }
                    }

                    ListView {
                        id: categoryList
                        objectName: "coreOptsCategoryList"
                        x: 12 * canvas.boardUnit
                        y: 52 * canvas.boardUnit
                        width: parent.width - 24 * canvas.boardUnit
                        height: parent.height - 64 * canvas.boardUnit
                        clip: true
                        spacing: 8 * canvas.boardUnit
                        model: canvas.categories
                        delegate: Rectangle {
                            id: catItem
                            required property int index
                            required property var modelData
                            readonly property bool active: canvas.coreSettings.activeCategoryIndex === catItem.index
                            readonly property bool zoneFocused: canvas.coreSettings.focusZone === 0 && active
                            objectName: "coreOptCategory." + catItem.index
                            width: categoryList.width
                            height: 52 * canvas.boardUnit
                            radius: 14 * canvas.boardUnit
                            color: zoneFocused ? Kit.Tokens.accent : (active ? Qt.alpha(Kit.Tokens.accent, 0.22) : ThemeInk.rowSurface)
                            border.width: (active && !zoneFocused ? 1.5 : (zoneFocused ? 0 : 1)) * canvas.boardUnit
                            border.color: active ? Kit.Tokens.accent : ThemeInk.hairline

                            CardLine {
                                x: 16 * canvas.boardUnit
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width - 84 * canvas.boardUnit
                                elide: Text.ElideRight
                                unit: canvas.boardUnit
                                boardLine: true
                                text: catItem.modelData.label ?? ""
                                size: 17
                                weight: catItem.active ? Font.DemiBold : Font.Normal
                                color: catItem.zoneFocused ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                            }

                            Row {
                                anchors.right: parent.right
                                anchors.rightMargin: 14 * canvas.boardUnit
                                anchors.verticalCenter: parent.verticalCenter
                                spacing: 8 * canvas.boardUnit

                                Rectangle {
                                    visible: (catItem.modelData.modifiedCount ?? 0) > 0
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 8 * canvas.boardUnit
                                    height: 8 * canvas.boardUnit
                                    radius: 4 * canvas.boardUnit
                                    color: catItem.zoneFocused ? Kit.Tokens.overAccent : Kit.Tokens.accent
                                }

                                Rectangle {
                                    anchors.verticalCenter: parent.verticalCenter
                                    height: 24 * canvas.boardUnit
                                    width: Math.max(28 * canvas.boardUnit, catCountText.implicitWidth + 14 * canvas.boardUnit)
                                    radius: 12 * canvas.boardUnit
                                    color: catItem.zoneFocused ? Qt.alpha(Kit.Tokens.overAccent, 0.20) : Kit.Tokens.inputSurface
                                    CardLine {
                                        id: catCountText
                                        anchors.centerIn: parent
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: String(catItem.modelData.count ?? 0)
                                        size: 13
                                        weight: Font.DemiBold
                                        color: catItem.zoneFocused ? Kit.Tokens.overAccent : Kit.Tokens.muted
                                    }
                                }
                            }

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: canvas.coreSettings.selectCategory(catItem.index)
                            }
                        }
                    }
                }

                // Center pane: scrollable option rows.
                Rectangle {
                    id: listPane
                    objectName: "coreOptsListPane"
                    x: canvas.leftPaneW + canvas.paneGap
                    y: 0
                    width: canvas.midPaneW
                    height: parent.height
                    radius: 20 * canvas.boardUnit
                    color: ThemeInk.glass
                    border.width: (canvas.coreSettings.focusZone === 1 ? 2 : 1) * canvas.boardUnit
                    border.color: canvas.coreSettings.focusZone === 1 ? Kit.Tokens.accent : ThemeInk.hairline

                    ListView {
                        id: rowsList
                        objectName: "coreOptsList"
                        visible: canvas.rows.length > 0
                        x: 14 * canvas.boardUnit
                        y: 14 * canvas.boardUnit
                        width: parent.width - 28 * canvas.boardUnit
                        height: parent.height - 28 * canvas.boardUnit
                        clip: true
                        spacing: 8 * canvas.boardUnit
                        model: canvas.rows
                        delegate: Rectangle {
                            id: optItem
                            required property int index
                            required property var modelData
                            readonly property bool focused: canvas.coreSettings.focusedRowIndex === optItem.index
                            readonly property bool activeFocused: focused && canvas.coreSettings.focusZone === 1
                            readonly property bool locked: optItem.modelData.locked ?? false
                            readonly property bool isSwitch: optItem.modelData.isSwitch ?? false
                            readonly property bool isOn: optItem.modelData.isOn ?? false
                            readonly property bool isModified: optItem.modelData.isModified ?? false
                            readonly property int effectTone: optItem.modelData.effectTone ?? 0
                            readonly property string effectLabel: optItem.modelData.effectLabel ?? ""
                            readonly property string scopeBadge: optItem.modelData.scopeBadge ?? ""
                            objectName: "coreOptRow." + optItem.index
                            width: rowsList.width
                            height: 68 * canvas.boardUnit
                            radius: 14 * canvas.boardUnit
                            opacity: optItem.locked ? 0.65 : 1.0
                            color: optItem.activeFocused ? Kit.Tokens.accent : (optItem.focused ? Qt.alpha(Kit.Tokens.accent, 0.22) : ThemeInk.rowSurface)
                            border.width: (optItem.focused && !optItem.activeFocused ? 1.5 : (optItem.activeFocused ? 0 : 1)) * canvas.boardUnit
                            border.color: optItem.focused ? Kit.Tokens.accent : ThemeInk.hairline

                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: canvas.coreSettings.activateRow(optItem.index)
                            }

                            Column {
                                x: 18 * canvas.boardUnit
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width - (optItem.isSwitch ? 120 : 250) * canvas.boardUnit
                                spacing: 4 * canvas.boardUnit

                                Row {
                                    width: parent.width
                                    spacing: 8 * canvas.boardUnit

                                    Rectangle {
                                        visible: optItem.isModified
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: 8 * canvas.boardUnit
                                        height: 8 * canvas.boardUnit
                                        radius: 4 * canvas.boardUnit
                                        color: optItem.activeFocused ? Kit.Tokens.overAccent : Kit.Tokens.accent
                                    }

                                    CardLine {
                                        objectName: "coreOptLabel." + optItem.index
                                        width: parent.width - (optItem.isModified ? 16 * canvas.boardUnit : 0)
                                        elide: Text.ElideRight
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: optItem.modelData.label ?? ""
                                        size: 18
                                        weight: optItem.focused ? Font.DemiBold : Font.Normal
                                        color: optItem.activeFocused ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                    }
                                }

                                Row {
                                    spacing: 8 * canvas.boardUnit
                                    visible: optItem.effectLabel.length > 0 || optItem.locked || optItem.scopeBadge.length > 0

                                    CardLine {
                                        visible: optItem.effectLabel.length > 0
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: optItem.effectLabel
                                        size: 13
                                        weight: Font.Medium
                                        color: optItem.activeFocused
                                            ? ThemeInk.overAccentMuted
                                            : (optItem.effectTone === 1
                                                ? Kit.Tokens.success
                                                : (optItem.effectTone === 3 ? Kit.Tokens.attention : Kit.Tokens.accent))
                                    }

                                    CardLine {
                                        visible: optItem.scopeBadge.length > 0
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: optItem.scopeBadge
                                        size: 13
                                        weight: Font.DemiBold
                                        color: optItem.activeFocused ? ThemeInk.overAccentMuted : Kit.Tokens.muted
                                    }

                                    CardLine {
                                        visible: optItem.locked
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.labels.lockedBadge ?? ""
                                        size: 13
                                        weight: Font.DemiBold
                                        color: optItem.activeFocused ? ThemeInk.overAccentMuted : Kit.Tokens.attention
                                    }
                                }
                            }

                            // Boolean toggle switch.
                            Rectangle {
                                visible: optItem.isSwitch
                                anchors.right: parent.right
                                anchors.rightMargin: 18 * canvas.boardUnit
                                anchors.verticalCenter: parent.verticalCenter
                                width: 62 * canvas.boardUnit
                                height: 32 * canvas.boardUnit
                                radius: 16 * canvas.boardUnit
                                color: optItem.isOn
                                    ? (optItem.activeFocused ? Kit.Tokens.overAccent : Kit.Tokens.accent)
                                    : (optItem.activeFocused ? Qt.alpha(Kit.Tokens.overAccent, 0.28) : ThemeInk.track)
                                Rectangle {
                                    x: optItem.isOn ? parent.width - width - 4 * canvas.boardUnit : 4 * canvas.boardUnit
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 24 * canvas.boardUnit
                                    height: 24 * canvas.boardUnit
                                    radius: 12 * canvas.boardUnit
                                    color: optItem.isOn && optItem.activeFocused ? Kit.Tokens.accent : Kit.Tokens.overAccent
                                }
                            }

                            // Multi-choice or numeric value stepper pill.
                            Rectangle {
                                visible: !optItem.isSwitch
                                anchors.right: parent.right
                                anchors.rightMargin: 16 * canvas.boardUnit
                                anchors.verticalCenter: parent.verticalCenter
                                height: 38 * canvas.boardUnit
                                width: Math.min(220 * canvas.boardUnit, Math.max(112 * canvas.boardUnit, valLabel.implicitWidth + 68 * canvas.boardUnit))
                                radius: 19 * canvas.boardUnit
                                color: optItem.activeFocused ? Qt.alpha(Kit.Tokens.overAccent, 0.18) : Kit.Tokens.inputSurface
                                border.width: 1 * canvas.boardUnit
                                border.color: optItem.activeFocused ? Qt.alpha(Kit.Tokens.overAccent, 0.40) : ThemeInk.hairline

                                Item {
                                    anchors.left: parent.left
                                    width: 28 * canvas.boardUnit
                                    height: parent.height
                                    CardChevron {
                                        anchors.centerIn: parent
                                        unit: canvas.boardUnit
                                        back: true
                                        side: 12
                                        ink: optItem.activeFocused ? Kit.Tokens.overAccent : Kit.Tokens.muted
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: canvas.coreSettings.stepRow(optItem.index, -1)
                                    }
                                }

                                CardLine {
                                    id: valLabel
                                    objectName: "coreOptValue." + optItem.index
                                    anchors.centerIn: parent
                                    width: parent.width - 56 * canvas.boardUnit
                                    horizontalAlignment: Text.AlignHCenter
                                    elide: Text.ElideRight
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: optItem.modelData.displayValue ?? ""
                                    size: 16
                                    weight: Font.DemiBold
                                    color: optItem.activeFocused ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                }

                                Item {
                                    anchors.right: parent.right
                                    width: 28 * canvas.boardUnit
                                    height: parent.height
                                    CardChevron {
                                        anchors.centerIn: parent
                                        unit: canvas.boardUnit
                                        side: 12
                                        ink: optItem.activeFocused ? Kit.Tokens.overAccent : Kit.Tokens.muted
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: canvas.coreSettings.stepRow(optItem.index, 1)
                                    }
                                }
                            }
                        }
                    }

                    // Clean empty state when no options exist for this core.
                    Item {
                        objectName: "coreOptsEmpty"
                        visible: canvas.rows.length === 0
                        anchors.fill: parent
                        anchors.margins: 36 * canvas.boardUnit
                        CardLine {
                            anchors.centerIn: parent
                            width: parent.width
                            horizontalAlignment: Text.AlignHCenter
                            wrapMode: Text.WordWrap
                            unit: canvas.boardUnit
                            boardLine: true
                            text: canvas.coreSettings.emptyMessage
                            size: 20
                            weight: Font.Normal
                            color: Kit.Tokens.muted
                        }
                    }
                }

                // Right pane: full hint, effect, note, and selectable choices inspector.
                Rectangle {
                    id: inspectorPane
                    objectName: "coreOptsInspector"
                    x: canvas.leftPaneW + canvas.midPaneW + canvas.paneGap * 2
                    y: 0
                    width: canvas.rightPaneW
                    height: parent.height
                    radius: 20 * canvas.boardUnit
                    color: ThemeInk.glass
                    border.width: 1 * canvas.boardUnit
                    border.color: ThemeInk.hairline

                    Flickable {
                        anchors.fill: parent
                        anchors.margins: 22 * canvas.boardUnit
                        contentWidth: width
                        contentHeight: inspectorCol.implicitHeight
                        clip: true
                        visible: canvas.hasFocusedRow

                        Column {
                            id: inspectorCol
                            width: parent.width
                            spacing: 16 * canvas.boardUnit

                            CardLine {
                                objectName: "coreOptsInspectorTitle"
                                width: parent.width
                                wrapMode: Text.WordWrap
                                unit: canvas.boardUnit
                                boardLine: true
                                text: canvas.focusedRow.label ?? ""
                                size: 24
                                weight: Font.DemiBold
                                color: Kit.Tokens.textStrong
                            }

                            Flow {
                                width: parent.width
                                spacing: 8 * canvas.boardUnit

                                Rectangle {
                                    visible: (canvas.focusedRow.category ?? "").length > 0
                                    height: 28 * canvas.boardUnit
                                    width: catBadgeTxt.implicitWidth + 20 * canvas.boardUnit
                                    radius: 14 * canvas.boardUnit
                                    color: Kit.Tokens.inputSurface
                                    border.width: 1 * canvas.boardUnit
                                    border.color: ThemeInk.hairline
                                    CardLine {
                                        id: catBadgeTxt
                                        anchors.centerIn: parent
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.focusedRow.category ?? ""
                                        size: 13
                                        weight: Font.DemiBold
                                        color: ThemeInk.body
                                    }
                                }

                                Rectangle {
                                    id: effBadge
                                    visible: (canvas.focusedRow.effectLabel ?? "").length > 0
                                    readonly property int effTone: canvas.focusedRow.effectTone ?? 0
                                    height: 28 * canvas.boardUnit
                                    width: effBadgeTxt.implicitWidth + 20 * canvas.boardUnit
                                    radius: 14 * canvas.boardUnit
                                    color: effBadge.effTone === 1 ? ThemeInk.successFill : (effBadge.effTone === 3 ? ThemeInk.attentionFill : Qt.alpha(Kit.Tokens.accent, 0.20))
                                    border.width: 1 * canvas.boardUnit
                                    border.color: effBadge.effTone === 1 ? Kit.Tokens.success : (effBadge.effTone === 3 ? Kit.Tokens.attention : Kit.Tokens.accent)
                                    CardLine {
                                        id: effBadgeTxt
                                        anchors.centerIn: parent
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.focusedRow.effectLabel ?? ""
                                        size: 13
                                        weight: Font.Bold
                                        color: effBadge.effTone === 1 ? Kit.Tokens.success : (effBadge.effTone === 3 ? Kit.Tokens.attention : Kit.Tokens.accent)
                                    }
                                }

                                Rectangle {
                                    visible: canvas.focusedRow.locked ?? false
                                    height: 28 * canvas.boardUnit
                                    width: lockBadgeTxt.implicitWidth + 20 * canvas.boardUnit
                                    radius: 14 * canvas.boardUnit
                                    color: ThemeInk.attentionFill
                                    border.width: 1 * canvas.boardUnit
                                    border.color: Kit.Tokens.attention
                                    CardLine {
                                        id: lockBadgeTxt
                                        anchors.centerIn: parent
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.labels.lockedBadge ?? ""
                                        size: 13
                                        weight: Font.Bold
                                        color: Kit.Tokens.attention
                                    }
                                }
                            }

                            Rectangle {
                                width: parent.width
                                height: 1 * canvas.boardUnit
                                color: ThemeInk.hairline
                            }

                            Column {
                                width: parent.width
                                spacing: 6 * canvas.boardUnit
                                CardLine {
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.labels.hintHeading ?? ""
                                    size: 12
                                    weight: Font.Bold
                                    spacing: 1.4
                                    color: Kit.Tokens.muted
                                }
                                CardLine {
                                    objectName: "coreOptsInspectorHint"
                                    width: parent.width
                                    wrapMode: Text.WordWrap
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    boardLineHeight: 26
                                    lineHeight: 26
                                    lineHeightMode: Text.FixedHeight
                                    text: canvas.focusedRow.hint ?? ""
                                    size: 17
                                    weight: Font.Normal
                                    color: Kit.Tokens.text
                                }
                            }

                            Rectangle {
                                objectName: "coreOptsInspectorNote"
                                visible: (canvas.focusedRow.note ?? "").length > 0
                                width: parent.width
                                height: noteCol.implicitHeight + 24 * canvas.boardUnit
                                radius: 14 * canvas.boardUnit
                                color: ThemeInk.attentionFill
                                border.width: 1 * canvas.boardUnit
                                border.color: Qt.alpha(Kit.Tokens.attention, 0.55)
                                Column {
                                    id: noteCol
                                    x: 14 * canvas.boardUnit
                                    y: 12 * canvas.boardUnit
                                    width: parent.width - 28 * canvas.boardUnit
                                    spacing: 4 * canvas.boardUnit
                                    CardLine {
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.labels.noteHeading ?? ""
                                        size: 11
                                        weight: Font.Bold
                                        spacing: 1.3
                                        color: Kit.Tokens.attention
                                    }
                                    CardLine {
                                        width: parent.width
                                        wrapMode: Text.WordWrap
                                        unit: canvas.boardUnit
                                        boardLine: true
                                        text: canvas.focusedRow.note ?? ""
                                        size: 15
                                        weight: Font.Normal
                                        color: Kit.Tokens.textStrong
                                    }
                                }
                            }

                            Column {
                                visible: (canvas.focusedRow.choices ?? []).length > 0
                                width: parent.width
                                spacing: 8 * canvas.boardUnit
                                CardLine {
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.labels.choicesHeading ?? ""
                                    size: 12
                                    weight: Font.Bold
                                    spacing: 1.4
                                    color: Kit.Tokens.muted
                                }
                                Column {
                                    width: parent.width
                                    spacing: 6 * canvas.boardUnit
                                    Repeater {
                                        model: canvas.focusedRow.choices ?? []
                                        delegate: Rectangle {
                                            id: choiceItem
                                            required property int index
                                            required property var modelData
                                            readonly property bool isCurrent: choiceItem.modelData.current ?? false
                                            readonly property bool isDefault: choiceItem.modelData.isDefault ?? false
                                            objectName: "coreOptChoice." + choiceItem.index
                                            width: parent.width
                                            height: 40 * canvas.boardUnit
                                            radius: 10 * canvas.boardUnit
                                            color: choiceItem.isCurrent ? Qt.alpha(Kit.Tokens.accent, 0.22) : Kit.Tokens.inputSurface
                                            border.width: 1 * canvas.boardUnit
                                            border.color: choiceItem.isCurrent ? Kit.Tokens.accent : ThemeInk.hairline

                                            CardLine {
                                                x: 14 * canvas.boardUnit
                                                anchors.verticalCenter: parent.verticalCenter
                                                width: parent.width - 150 * canvas.boardUnit
                                                elide: Text.ElideRight
                                                unit: canvas.boardUnit
                                                boardLine: true
                                                text: choiceItem.modelData.label ?? ""
                                                size: 15
                                                weight: choiceItem.isCurrent ? Font.DemiBold : Font.Normal
                                                color: choiceItem.isCurrent ? Kit.Tokens.textStrong : ThemeInk.body
                                            }

                                            Row {
                                                anchors.right: parent.right
                                                anchors.rightMargin: 12 * canvas.boardUnit
                                                anchors.verticalCenter: parent.verticalCenter
                                                spacing: 6 * canvas.boardUnit

                                                CardLine {
                                                    visible: choiceItem.isDefault
                                                    unit: canvas.boardUnit
                                                    boardLine: true
                                                    text: canvas.labels.defaultBadge ?? ""
                                                    size: 12
                                                    weight: Font.Medium
                                                    color: Kit.Tokens.muted
                                                }

                                                CardLine {
                                                    visible: choiceItem.isCurrent
                                                    unit: canvas.boardUnit
                                                    boardLine: true
                                                    text: canvas.labels.currentBadge ?? ""
                                                    size: 12
                                                    weight: Font.Bold
                                                    color: Kit.Tokens.accent
                                                }
                                            }

                                            MouseArea {
                                                anchors.fill: parent
                                                cursorShape: Qt.PointingHandCursor
                                                onClicked: canvas.coreSettings.setChoiceValue(choiceItem.modelData.value ?? "")
                                            }
                                        }
                                    }
                                }
                            }

                            Rectangle {
                                width: parent.width
                                height: 1 * canvas.boardUnit
                                color: ThemeInk.hairline
                            }

                            CardLine {
                                objectName: "coreOptsInspectorStatus"
                                width: parent.width
                                wrapMode: Text.WordWrap
                                unit: canvas.boardUnit
                                boardLine: true
                                text: canvas.focusedRow.liveStatus ?? ""
                                size: 14
                                weight: Font.Medium
                                color: (canvas.focusedRow.locked ?? false) ? Kit.Tokens.attention : Kit.Tokens.success
                            }

                            Rectangle {
                                objectName: "coreOptsNotice"
                                visible: canvas.coreSettings.notice.length > 0
                                width: parent.width
                                height: noticeText.implicitHeight + 18 * canvas.boardUnit
                                radius: 12 * canvas.boardUnit
                                color: Qt.alpha(Kit.Tokens.accent, 0.16)
                                border.width: 1 * canvas.boardUnit
                                border.color: Qt.alpha(Kit.Tokens.accent, 0.45)
                                CardLine {
                                    id: noticeText
                                    x: 12 * canvas.boardUnit
                                    y: 9 * canvas.boardUnit
                                    width: parent.width - 24 * canvas.boardUnit
                                    wrapMode: Text.WordWrap
                                    unit: canvas.boardUnit
                                    boardLine: true
                                    text: canvas.coreSettings.notice
                                    size: 14
                                    weight: Font.Medium
                                    color: Kit.Tokens.textStrong
                                }
                            }
                        }
                    }

                    CardLine {
                        visible: !canvas.hasFocusedRow
                        anchors.centerIn: parent
                        width: parent.width - 48 * canvas.boardUnit
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.WordWrap
                        unit: canvas.boardUnit
                        boardLine: true
                        text: canvas.labels.inspectorEmpty ?? ""
                        size: 16
                        weight: Font.Normal
                        color: Kit.Tokens.muted
                    }
                }
            }

            // Bottom consolidated footer: help bar on left, counter on right.
            Item {
                objectName: "coreOptsFooter"
                x: canvas.outerPadX
                y: canvas.height - 64 * canvas.boardUnit
                width: canvas.contentW
                height: 40 * canvas.boardUnit

                EclipseBoardHelpBar {
                    objectName: "coreOptsHelpBar"
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    unit: canvas.boardUnit
                    entriesJson: canvas.coreSettings.helpJson
                    padFamily: canvas.padFamily
                }

                CardLine {
                    objectName: "coreOptsCounter"
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    unit: canvas.boardUnit
                    boardLine: true
                    text: canvas.coreSettings.counterText
                    size: 17
                    weight: Font.Medium
                    color: Kit.Tokens.muted
                }
            }
        }
    }
}
