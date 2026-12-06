pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.App

// Pause drawer root layout: 3-slot quick-state strip and primary action rows.
FocusScope {
    id: pauseRootArea
    objectName: "pauseRootLayout"
    required property var host
    signal restartFocusRequested()

    readonly property alias quickStripControl: quickStripControl
    readonly property alias quickStateStrip: quickStateStrip
    readonly property alias pauseRootRep: pauseRootRep

    Column {
        id: quickStateStrip
        objectName: "quickStateStrip"
        visible: pauseRootArea.host.isPauseRoot && (pauseRootArea.host.quickStrip?.visible ?? false)
        x: 0
        y: 56 * pauseRootArea.host.unit
        width: pauseRootArea.width
        spacing: 6 * pauseRootArea.host.unit
        property int stripSlot: 0
        property int stripRow: 0
        Kit.Walkable {
            id: quickStripControl
            objectName: "quickStripFocus"
            controller: pauseRootArea.host.controller
            width: 0
            height: 0
            onActivated: {
                const slots = pauseRootArea.host.quickStrip?.slots ?? []
                const s = slots[quickStateStrip.stripSlot]
                if (!s) return
                if (quickStateStrip.stripRow === 0) pauseRootArea.host.quickSlotSaved(s.slot)
                else if (s.exists) pauseRootArea.host.quickSlotLoaded(s.slot)
            }
            Keys.onLeftPressed: {
                if (quickStateStrip.stripSlot > 0) {
                    quickStateStrip.stripSlot -= 1
                } else {
                    pauseRootArea.host.quickStripStepped(-1)
                    const n = (pauseRootArea.host.quickStrip?.slots ?? []).length
                    quickStateStrip.stripSlot = n > 0 ? n - 1 : 0
                }
            }
            Keys.onRightPressed: {
                const n = (pauseRootArea.host.quickStrip?.slots ?? []).length
                if (quickStateStrip.stripSlot + 1 < n) {
                    quickStateStrip.stripSlot += 1
                } else {
                    quickStateStrip.stripSlot = 0
                    pauseRootArea.host.quickStripStepped(1)
                }
            }
            Keys.onUpPressed: {
                if (quickStateStrip.stripRow > 0) {
                    quickStateStrip.stripRow = 0
                } else {
                    pauseRootArea.host.focused(0)
                    const first = pauseRootRep.itemAt(0)
                    if (first) first.forceActiveFocus()
                }
            }
            Keys.onDownPressed: {
                if (quickStateStrip.stripRow === 0) {
                    quickStateStrip.stripRow = 1
                } else {
                    pauseRootArea.host.focused(1)
                    const second = pauseRootRep.itemAt(1)
                    if (second) second.forceActiveFocus()
                }
            }
        }
        Rectangle {
            width: parent.width
            height: 122 * pauseRootArea.host.unit
            radius: 14 * pauseRootArea.host.unit
            color: Kit.Tokens.inputSurface
            border.width: 1 * pauseRootArea.host.unit
            border.color: ThemeInk.hairline
            Column {
                anchors.fill: parent
                anchors.margins: 8 * pauseRootArea.host.unit
                spacing: 6 * pauseRootArea.host.unit
                Item {
                    width: parent.width
                    height: 22 * pauseRootArea.host.unit
                    CardLine {
                        objectName: "quickStripHeader"
                        unit: pauseRootArea.host.unit
                        boardLine: true
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        text: pauseRootArea.host.quickStrip?.header ?? ""
                        color: Kit.Tokens.textStrong
                        size: 13
                        weight: Font.DemiBold
                    }
                    Row {
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: 6 * pauseRootArea.host.unit
                        Rectangle {
                            objectName: "quickStripPrev"
                            width: 22 * pauseRootArea.host.unit
                            height: 20 * pauseRootArea.host.unit
                            radius: 10 * pauseRootArea.host.unit
                            color: Kit.Tokens.surface
                            border.width: 1 * pauseRootArea.host.unit
                            border.color: ThemeInk.hairline
                            CardChevron {
                                unit: pauseRootArea.host.unit
                                back: true
                                side: 11
                                ink: Kit.Tokens.textStrong
                                anchors.centerIn: parent
                            }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: pauseRootArea.host.quickStripStepped(-1)
                            }
                        }
                        Rectangle {
                            objectName: "quickStripNext"
                            width: 22 * pauseRootArea.host.unit
                            height: 20 * pauseRootArea.host.unit
                            radius: 10 * pauseRootArea.host.unit
                            color: Kit.Tokens.surface
                            border.width: 1 * pauseRootArea.host.unit
                            border.color: ThemeInk.hairline
                            CardChevron {
                                unit: pauseRootArea.host.unit
                                side: 11
                                ink: Kit.Tokens.textStrong
                                anchors.centerIn: parent
                            }
                            MouseArea {
                                anchors.fill: parent
                                onClicked: pauseRootArea.host.quickStripStepped(1)
                            }
                        }
                    }
                }
                Row {
                    width: parent.width
                    height: 78 * pauseRootArea.host.unit
                    spacing: 6 * pauseRootArea.host.unit
                    Repeater {
                        model: pauseRootArea.host.quickStrip ? pauseRootArea.host.quickStrip.slots : null
                        Rectangle {
                            id: qSlot
                            required property int index
                            required property var modelData
                            objectName: "quickSlot." + qSlot.modelData.slot
                            width: (parent.width - 12 * pauseRootArea.host.unit) / 3
                            height: 78 * pauseRootArea.host.unit
                            radius: 8 * pauseRootArea.host.unit
                            color: Kit.Tokens.inputSurface
                            border.width: (qSlot.modelData.selected ? 2 : 1) * pauseRootArea.host.unit
                            border.color: qSlot.modelData.selected ? Kit.Tokens.accent : ThemeInk.hairline
                            Rectangle {
                                x: 5 * pauseRootArea.host.unit
                                y: 4 * pauseRootArea.host.unit
                                width: parent.width - 10 * pauseRootArea.host.unit
                                height: 44 * pauseRootArea.host.unit
                                radius: 6 * pauseRootArea.host.unit
                                color: Kit.Tokens.surface
                                clip: true
                                Image {
                                    anchors.fill: parent
                                    visible: qSlot.modelData.exists && qSlot.modelData.picture.length > 0
                                    source: qSlot.modelData.picture
                                    fillMode: Image.PreserveAspectCrop
                                    asynchronous: true
                                }
                                CardLine {
                                    visible: !qSlot.modelData.exists || qSlot.modelData.picture.length === 0
                                    unit: pauseRootArea.host.unit
                                    boardLine: true
                                    anchors.centerIn: parent
                                    text: qSlot.modelData.label
                                    color: Kit.Tokens.muted
                                    size: 12
                                }
                            }
                            Row {
                                x: 5 * pauseRootArea.host.unit
                                y: 52 * pauseRootArea.host.unit
                                width: parent.width - 10 * pauseRootArea.host.unit
                                height: 20 * pauseRootArea.host.unit
                                spacing: 4 * pauseRootArea.host.unit
                                Rectangle {
                                    objectName: "quickSlotSave." + qSlot.modelData.slot
                                    width: (parent.width - 4 * pauseRootArea.host.unit) / 2
                                    height: parent.height
                                    radius: 5 * pauseRootArea.host.unit
                                    color: Qt.alpha(Kit.Tokens.accent, 0.22)
                                    border.width: (quickStripControl.activeFocus && quickStateStrip.stripSlot === qSlot.index && quickStateStrip.stripRow === 0 ? 2 : 0) * pauseRootArea.host.unit
                                    border.color: Kit.Tokens.accent
                                    CardLine {
                                        unit: pauseRootArea.host.unit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: pauseRootArea.host.quickStrip?.saveLabel ?? ""
                                        color: Kit.Tokens.textStrong
                                        size: 11
                                        weight: Font.DemiBold
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        onClicked: pauseRootArea.host.quickSlotSaved(qSlot.modelData.slot)
                                    }
                                }
                                Rectangle {
                                    objectName: "quickSlotLoad." + qSlot.modelData.slot
                                    width: (parent.width - 4 * pauseRootArea.host.unit) / 2
                                    height: parent.height
                                    radius: 5 * pauseRootArea.host.unit
                                    opacity: qSlot.modelData.exists ? 1.0 : 0.4
                                    color: qSlot.modelData.exists ? Kit.Tokens.accent : ThemeInk.rowSurface
                                    border.width: (quickStripControl.activeFocus && quickStateStrip.stripSlot === qSlot.index && quickStateStrip.stripRow === 1 ? 2 : 0) * pauseRootArea.host.unit
                                    border.color: Kit.Tokens.accent
                                    CardLine {
                                        unit: pauseRootArea.host.unit
                                        boardLine: true
                                        anchors.centerIn: parent
                                        text: pauseRootArea.host.quickStrip?.loadLabel ?? ""
                                        color: qSlot.modelData.exists ? Kit.Tokens.overAccent : Kit.Tokens.textStrong
                                        size: 11
                                        weight: Font.DemiBold
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        enabled: qSlot.modelData.exists
                                        onClicked: pauseRootArea.host.quickSlotLoaded(qSlot.modelData.slot)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Repeater {
        id: pauseRootRep
        model: pauseRootArea.host.isPauseRoot ? pauseRootArea.host.rows : null
        onCountChanged: if (pauseRootArea.host.isPauseRoot && pauseRootArea.host.visible && pauseRootArea.host.open) pauseRootArea.restartFocusRequested()
        delegate: MenuRowEclipse {
            id: pRow
            required property int index
            required property var model
            objectName: "cardRow." + pRow.index
            x: pRow.index === 2 ? (pauseRootArea.width + 8 * pauseRootArea.host.unit) / 2 : 0
            y: pRow.index === 0
                ? 0
                : (pRow.index === 1 || pRow.index === 2
                    ? quickStateStrip.y + quickStateStrip.height + 8 * pauseRootArea.host.unit
                    : quickStateStrip.y + quickStateStrip.height + 58 * pauseRootArea.host.unit + (pRow.index - 3) * 58 * pauseRootArea.host.unit)
            width: (pRow.index === 1 || pRow.index === 2) ? (pauseRootArea.width - 8 * pauseRootArea.host.unit) / 2 : pauseRootArea.width
            unit: pauseRootArea.host.unit
            pixelScale: pauseRootArea.host.pixelScale
            rowIndex: pRow.index
            padFamily: pauseRootArea.host.padFamily
            controller: pauseRootArea.host.controller
            menu: false
            compactDrawer: true
            continueCard: false
            label: pRow.model.label
            value: pRow.model.value
            icon: pRow.model.icon ?? ""
            steps: pRow.model.steps ?? false
            opens: pRow.model.opens ?? false
            dimmed: pRow.model.dimmed ?? false
            sectionEnd: false
            rowMeta: pauseRootArea.host.drawerLabels?.rowMeta?.[pRow.index] ?? null
            current: pauseRootArea.host.current === pRow.index
            focus: pauseRootArea.host.isPauseRoot && pauseRootArea.host.current === pRow.index
            onActivated: pauseRootArea.host.chosen(pRow.index)
            onActiveFocusChanged: if (pRow.activeFocus && pauseRootArea.host.isPauseRoot && pauseRootArea.host.current !== pRow.index) pauseRootArea.host.focused(pRow.index)
            Keys.onUpPressed: (event) => {
                if (pRow.index > 0) {
                    pauseRootArea.host.focused(pRow.index - 1)
                    const prev = pauseRootRep.itemAt(pRow.index - 1)
                    if (prev) prev.forceActiveFocus()
                }
                event.accepted = true
            }
            Keys.onDownPressed: (event) => {
                if (pRow.index + 1 < pauseRootRep.count) {
                    pauseRootArea.host.focused(pRow.index + 1)
                    const next = pauseRootRep.itemAt(pRow.index + 1)
                    if (next) next.forceActiveFocus()
                }
                event.accepted = true
            }
            Keys.onLeftPressed: (event) => pauseRootArea.host.stepped(pRow.index, -1, event.isAutoRepeat)
            Keys.onRightPressed: (event) => pauseRootArea.host.stepped(pRow.index, 1, event.isAutoRepeat)
            Keys.onPressed: (event) => pauseRootArea.host.keyed(event.key)
        }
    }
}
