pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import EmuSen.Kit as Kit
import EmuSen.App

// Left Cheat Search workbench pane: mode controls, keypad, and Scan/Undo CTA.
Rectangle {
    id: leftPane
    objectName: "csLeftPane"
    required property var host

    readonly property alias opRepeater: opRepeater
    readonly property alias spacePill: csSpacePill
    readonly property alias aobInput: csAobInput
    readonly property alias romScanBtn: csRomScanBtn
    readonly property alias aobKeypadBtn: csAobKeypadBtn
    readonly property alias ptrTargetInput: csPtrTargetInput
    readonly property alias ptrKeypadBtn: csPtrKeypadBtn
    readonly property alias scanBtn: csScanBtn

    width: 530 * leftPane.host.boardUnit
    height: parent.height
    radius: 18 * leftPane.host.boardUnit
    color: ThemeInk.rowSurface
    border.width: 1 * leftPane.host.boardUnit
    border.color: ThemeInk.hairline

    Column {
        anchors.fill: parent
        anchors.margins: 16 * leftPane.host.boardUnit
        spacing: 8 * leftPane.host.boardUnit

        // Value mode controls.
        Column {
            visible: leftPane.host.v?.isModeValue ?? true
            width: parent.width
            spacing: 8 * leftPane.host.boardUnit

            CardLine {
                unit: leftPane.host.boardUnit
                boardLine: true
                text: leftPane.host.v?.labels?.opHeader ?? ""
                color: Kit.Tokens.muted
                size: 14
                weight: Font.DemiBold
            }

            Grid {
                id: opGrid
                objectName: "csOpGrid"
                columns: 3
                width: parent.width
                columnSpacing: 6 * leftPane.host.boardUnit
                rowSpacing: 6 * leftPane.host.boardUnit

                Repeater {
                    id: opRepeater
                    model: 12
                    CheatSearchButton {
                        id: opBtn
                        required property int index
                        readonly property var rowOp: leftPane.host.v?.ops?.[opBtn.index] ?? null
                        objectName: "csOp." + opBtn.index
                        controller: leftPane.host.frameController
                        boardUnit: leftPane.host.boardUnit
                        width: (leftPane.width - 32 * leftPane.host.boardUnit - 12 * leftPane.host.boardUnit) / 3
                        height: 32 * leftPane.host.boardUnit
                        enabled: opBtn.rowOp?.enabled ?? true
                        active: opBtn.rowOp?.active ?? false
                        toggleTone: true
                        boxOpacity: opBtn.enabled ? 1.0 : 0.35
                        text: opBtn.rowOp?.label ?? ""
                        textSize: 13
                        onActivated: leftPane.host.searchModel.setOp(opBtn.rowOp?.id ?? "")
                        Keys.onLeftPressed: (e) => {
                            const rowStart = Math.floor(opBtn.index / 3) * 3
                            for (let k = opBtn.index - 1; k >= rowStart; k--) {
                                const it = opRepeater.itemAt(k)
                                if (it && it.enabled) { it.forceActiveFocus(); e.accepted = true; return }
                            }
                        }
                        Keys.onRightPressed: (e) => {
                            const rowEnd = Math.min(11, Math.floor(opBtn.index / 3) * 3 + 2)
                            for (let k = opBtn.index + 1; k <= rowEnd; k++) {
                                const it = opRepeater.itemAt(k)
                                if (it && it.enabled) { it.forceActiveFocus(); e.accepted = true; return }
                            }
                            leftPane.host.navCenterOrRight.forceActiveFocus()
                            e.accepted = true
                        }
                        Keys.onUpPressed: (e) => {
                            for (let k = opBtn.index - 3; k >= 0; k -= 3) {
                                const it = opRepeater.itemAt(k)
                                if (it && it.enabled) { it.forceActiveFocus(); e.accepted = true; return }
                            }
                            const col = opBtn.index % 3
                            (col === 0 ? leftPane.host.mode0 : (col === 1 ? leftPane.host.mode1 : leftPane.host.mode2)).forceActiveFocus()
                            e.accepted = true
                        }
                        Keys.onDownPressed: (e) => {
                            for (let k = opBtn.index + 3; k < 12; k += 3) {
                                const it = opRepeater.itemAt(k)
                                if (it && it.enabled) { it.forceActiveFocus(); e.accepted = true; return }
                            }
                            (opBtn.index % 3 === 2 ? csAllSpacesPill : csSpacePill).forceActiveFocus()
                            e.accepted = true
                        }
                    }
                }
            }

            Item {
                width: parent.width
                height: 30 * leftPane.host.boardUnit
                CardLine {
                    unit: leftPane.host.boardUnit
                    boardLine: true
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    text: leftPane.host.v?.labels?.formatHeader ?? ""
                    color: Kit.Tokens.muted
                    size: 12
                    weight: Font.Bold
                }
                CheatSearchButton {
                    id: csAllSpacesPill
                    objectName: "csAllSpacesPill"
                    controller: leftPane.host.frameController
                    boardUnit: leftPane.host.boardUnit
                    anchors.right: parent.right
                    width: 128 * leftPane.host.boardUnit
                    height: 28 * leftPane.host.boardUnit
                    active: leftPane.host.v?.showAllSpaces ?? false
                    toggleTone: true
                    text: leftPane.host.v?.labels?.showAllSpaces ?? ""
                    textSize: 12
                    onActivated: leftPane.host.searchModel.toggleShowAllSpaces()
                    KeyNavigation.up: opRepeater.count > 11 ? ((opRepeater.itemAt(11)?.enabled ?? false) ? opRepeater.itemAt(11) : opRepeater.itemAt(5)) : leftPane.host.mode2
                    KeyNavigation.left: csSpacePill
                    KeyNavigation.right: leftPane.host.navCenterOrRight
                    KeyNavigation.down: csSpacePill
                }
            }

            Kit.Walkable {
                id: csSpacePill
                objectName: "csSpacePill"
                controller: leftPane.host.frameController
                width: parent.width
                height: 32 * leftPane.host.boardUnit
                onActivated: leftPane.host.searchModel.cycleSpace()
                KeyNavigation.up: opRepeater.count > 9 ? ((opRepeater.itemAt(9)?.enabled ?? false) ? opRepeater.itemAt(9) : opRepeater.itemAt(3)) : leftPane.host.mode0
                KeyNavigation.right: leftPane.host.navCenterOrRight
                KeyNavigation.down: csWidth0
                Rectangle {
                    anchors.fill: parent
                    radius: 8 * leftPane.host.boardUnit
                    color: Kit.Tokens.inputSurface
                    border.width: (csSpacePill.activeFocus ? 2 : 1) * leftPane.host.boardUnit
                    border.color: csSpacePill.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                    CardLine {
                        unit: leftPane.host.boardUnit
                        boardLine: true
                        anchors.left: parent.left
                        anchors.leftMargin: 10 * leftPane.host.boardUnit
                        anchors.right: parent.right
                        anchors.rightMargin: 10 * leftPane.host.boardUnit
                        anchors.verticalCenter: parent.verticalCenter
                        text: leftPane.host.v?.spaceLabel ?? ""
                        color: Kit.Tokens.textStrong
                        size: 14
                        weight: Font.DemiBold
                    }
                }
            }

            // Width 8/16/32.
            Row {
                width: parent.width
                spacing: 6 * leftPane.host.boardUnit
                CheatSearchButton {
                    id: csWidth0
                    objectName: "csWidth1"
                    controller: leftPane.host.frameController
                    boardUnit: leftPane.host.boardUnit
                    width: (parent.width - 12 * leftPane.host.boardUnit) / 3
                    height: 36 * leftPane.host.boardUnit
                    active: (leftPane.host.v?.width ?? 2) === 1
                    toggleTone: true
                    text: leftPane.host.v?.labels?.width8 ?? ""
                    onActivated: leftPane.host.searchModel.setWidth(1)
                    KeyNavigation.up: csSpacePill
                    KeyNavigation.right: csWidth1
                    KeyNavigation.down: csSign0
                }
                CheatSearchButton {
                    id: csWidth1
                    objectName: "csWidth2"
                    controller: leftPane.host.frameController
                    boardUnit: leftPane.host.boardUnit
                    width: csWidth0.width
                    height: csWidth0.height
                    active: (leftPane.host.v?.width ?? 2) === 2
                    toggleTone: true
                    text: leftPane.host.v?.labels?.width16 ?? ""
                    onActivated: leftPane.host.searchModel.setWidth(2)
                    KeyNavigation.up: csSpacePill
                    KeyNavigation.left: csWidth0
                    KeyNavigation.right: csWidth2
                    KeyNavigation.down: csSign1
                }
                CheatSearchButton {
                    id: csWidth2
                    objectName: "csWidth4"
                    controller: leftPane.host.frameController
                    boardUnit: leftPane.host.boardUnit
                    width: csWidth0.width
                    height: csWidth0.height
                    active: (leftPane.host.v?.width ?? 2) === 4
                    toggleTone: true
                    text: leftPane.host.v?.labels?.width32 ?? ""
                    onActivated: leftPane.host.searchModel.setWidth(4)
                    KeyNavigation.up: csSpacePill
                    KeyNavigation.left: csWidth1
                    KeyNavigation.right: leftPane.host.navCenterOrRight
                    KeyNavigation.down: csSign2
                }
            }

            // Sign Unsigned/Signed/Float.
            Row {
                width: parent.width
                spacing: 6 * leftPane.host.boardUnit
                CheatSearchButton {
                    id: csSign0
                    objectName: "csSignUnsigned"
                    controller: leftPane.host.frameController
                    boardUnit: leftPane.host.boardUnit
                    width: csWidth0.width
                    height: csWidth0.height
                    active: leftPane.host.v?.isSignUnsigned ?? true
                    toggleTone: true
                    text: leftPane.host.v?.labels?.signUnsigned ?? ""
                    onActivated: leftPane.host.searchModel.setSignKind(0)
                    KeyNavigation.up: csWidth0
                    KeyNavigation.right: csSign1
                    KeyNavigation.down: csBase0
                }
                CheatSearchButton {
                    id: csSign1
                    objectName: "csSignSigned"
                    controller: leftPane.host.frameController
                    boardUnit: leftPane.host.boardUnit
                    width: csWidth0.width
                    height: csWidth0.height
                    active: leftPane.host.v?.isSignSigned ?? false
                    toggleTone: true
                    text: leftPane.host.v?.labels?.signSigned ?? ""
                    onActivated: leftPane.host.searchModel.setSignKind(1)
                    KeyNavigation.up: csWidth1
                    KeyNavigation.left: csSign0
                    KeyNavigation.right: csSign2
                    KeyNavigation.down: csBase1
                }
                CheatSearchButton {
                    id: csSign2
                    objectName: "csSignFloat"
                    controller: leftPane.host.frameController
                    boardUnit: leftPane.host.boardUnit
                    width: csWidth0.width
                    height: csWidth0.height
                    active: leftPane.host.v?.isSignFloat ?? false
                    toggleTone: true
                    text: leftPane.host.v?.labels?.signFloat ?? ""
                    onActivated: leftPane.host.searchModel.setSignKind(2)
                    KeyNavigation.up: csWidth2
                    KeyNavigation.left: csSign1
                    KeyNavigation.right: leftPane.host.navCenterOrRight
                    KeyNavigation.down: csEndianBtn
                }
            }

            // Base / Aligned / Endian.
            Row {
                width: parent.width
                spacing: 6 * leftPane.host.boardUnit
                CheatSearchButton {
                    id: csBase0
                    objectName: "csBaseDec"
                    controller: leftPane.host.frameController
                    boardUnit: leftPane.host.boardUnit
                    width: 82 * leftPane.host.boardUnit
                    height: 36 * leftPane.host.boardUnit
                    active: leftPane.host.v?.isBaseDec ?? true
                    toggleTone: true
                    text: leftPane.host.v?.labels?.baseDec ?? ""
                    onActivated: leftPane.host.searchModel.setBaseKind(0)
                    KeyNavigation.up: csSign0
                    KeyNavigation.right: csBase1
                    KeyNavigation.down: csValMinus.enabled ? csValMinus : ((leftPane.host.v?.padOpen ?? false) && padRepeater.count > 0 ? padRepeater.itemAt(0) : csScanBtn)
                }
                CheatSearchButton {
                    id: csBase1
                    objectName: "csBaseHex"
                    controller: leftPane.host.frameController
                    boardUnit: leftPane.host.boardUnit
                    width: 82 * leftPane.host.boardUnit
                    height: csBase0.height
                    active: leftPane.host.v?.isBaseHex ?? false
                    toggleTone: true
                    text: leftPane.host.v?.labels?.baseHex ?? ""
                    onActivated: leftPane.host.searchModel.setBaseKind(1)
                    KeyNavigation.up: csSign1
                    KeyNavigation.left: csBase0
                    KeyNavigation.right: csAlignBtn
                    KeyNavigation.down: csValMinus.enabled ? csValMinus : ((leftPane.host.v?.padOpen ?? false) && padRepeater.count > 0 ? padRepeater.itemAt(0) : csScanBtn)
                }
                CheatSearchButton {
                    id: csAlignBtn
                    objectName: "csAlignBtn"
                    controller: leftPane.host.frameController
                    boardUnit: leftPane.host.boardUnit
                    width: parent.width - 262 * leftPane.host.boardUnit
                    height: csBase0.height
                    active: leftPane.host.v?.aligned ?? true
                    toggleTone: true
                    text: (leftPane.host.v?.aligned ?? true) ? (leftPane.host.v?.labels?.alignedOn ?? "") : (leftPane.host.v?.labels?.alignedOff ?? "")
                    onActivated: leftPane.host.searchModel.toggleAligned()
                    KeyNavigation.up: csSign1
                    KeyNavigation.left: csBase1
                    KeyNavigation.right: csEndianBtn
                    KeyNavigation.down: csValPlus.enabled ? csValPlus : csKeypadToggle
                }
                CheatSearchButton {
                    id: csEndianBtn
                    objectName: "csEndianBtn"
                    controller: leftPane.host.frameController
                    boardUnit: leftPane.host.boardUnit
                    width: 80 * leftPane.host.boardUnit
                    height: csBase0.height
                    text: leftPane.host.v?.endianLabel ?? ""
                    onActivated: leftPane.host.searchModel.cycleEndian()
                    KeyNavigation.up: csSign2
                    KeyNavigation.left: csAlignBtn
                    KeyNavigation.right: leftPane.host.navCenterOrRight
                    KeyNavigation.down: csKeypadToggle
                }
            }

            // Target value row (input + Keypad) and 4-button nudge row (-10, -1, +1, +10).
            Row {
                width: parent.width
                spacing: 6 * leftPane.host.boardUnit
                opacity: (leftPane.host.v?.lockValue ?? false) ? 0.45 : 1.0
                TextField {
                    id: csValueInput
                    objectName: "csValueInput"
                    width: parent.width - 116 * leftPane.host.boardUnit
                    height: 38 * leftPane.host.boardUnit
                    topPadding: 4 * leftPane.host.boardUnit
                    bottomPadding: 4 * leftPane.host.boardUnit
                    leftPadding: 10 * leftPane.host.boardUnit
                    rightPadding: 10 * leftPane.host.boardUnit
                    verticalAlignment: TextInput.AlignVCenter
                    enabled: !(leftPane.host.v?.lockValue ?? false)
                    text: leftPane.host.v?.valueText ?? ""
                    placeholderText: leftPane.host.v?.labels?.valuePlaceholder ?? ""
                    color: Kit.Tokens.textStrong
                    placeholderTextColor: Kit.Tokens.muted
                    font.family: Kit.Tokens.faceCode
                    font.pixelSize: 15 * leftPane.host.boardUnit
                    onTextEdited: leftPane.host.searchModel.setValueText(text)
                    Keys.onUpPressed: csBase1.forceActiveFocus()
                    Keys.onDownPressed: (csValMinus.enabled ? csValMinus : csScanBtn).forceActiveFocus()
                    background: Rectangle {
                        radius: 8 * leftPane.host.boardUnit
                        color: Kit.Tokens.inputSurface
                        border.width: (csValueInput.activeFocus ? 2 : 1) * leftPane.host.boardUnit
                        border.color: csValueInput.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                    }
                }
                CheatSearchButton {
                    id: csKeypadToggle
                    objectName: "csKeypadToggle"
                    controller: leftPane.host.frameController
                    boardUnit: leftPane.host.boardUnit
                    width: 110 * leftPane.host.boardUnit
                    height: 38 * leftPane.host.boardUnit
                    active: leftPane.host.v?.padOpen ?? false
                    toggleTone: true
                    text: leftPane.host.v?.labels?.padToggle ?? ""
                    textSize: 13
                    onActivated: leftPane.host.searchModel.togglePadKind(0)
                    KeyNavigation.up: csEndianBtn
                    KeyNavigation.left: csValPlus10.enabled ? csValPlus10 : csEndianBtn
                    KeyNavigation.right: leftPane.host.navCenterOrRight
                    KeyNavigation.down: (leftPane.host.v?.padOpen ?? false) && padRepeater.count > 0 ? padRepeater.itemAt(0) : csScanBtn
                }
            }

            Row {
                width: parent.width
                spacing: 6 * leftPane.host.boardUnit
                opacity: (leftPane.host.v?.lockValue ?? false) ? 0.45 : 1.0
                CheatSearchButton {
                    id: csValMinus10
                    objectName: "csValMinus10"
                    controller: leftPane.host.frameController
                    boardUnit: leftPane.host.boardUnit
                    width: (parent.width - 18 * leftPane.host.boardUnit) / 4
                    height: 30 * leftPane.host.boardUnit
                    boxRadius: 7 * leftPane.host.boardUnit
                    enabled: !(leftPane.host.v?.lockValue ?? false)
                    monoFont: true
                    text: leftPane.host.v?.labels?.nudgeMinus10 ?? ""
                    textSize: 12
                    onActivated: leftPane.host.searchModel.nudgeValue(-10)
                    KeyNavigation.up: csBase0
                    KeyNavigation.right: csValMinus
                    KeyNavigation.down: (leftPane.host.v?.padOpen ?? false) && padRepeater.count > 0 ? padRepeater.itemAt(0) : csScanBtn
                }
                CheatSearchButton {
                    id: csValMinus
                    objectName: "csValMinus"
                    controller: leftPane.host.frameController
                    boardUnit: leftPane.host.boardUnit
                    width: csValMinus10.width
                    height: 30 * leftPane.host.boardUnit
                    boxRadius: 7 * leftPane.host.boardUnit
                    enabled: !(leftPane.host.v?.lockValue ?? false)
                    monoFont: true
                    text: leftPane.host.v?.labels?.nudgeMinus1 ?? ""
                    textSize: 12
                    onActivated: leftPane.host.searchModel.nudgeValue(-1)
                    KeyNavigation.up: csBase0
                    KeyNavigation.left: csValMinus10
                    KeyNavigation.right: csValPlus
                    KeyNavigation.down: (leftPane.host.v?.padOpen ?? false) && padRepeater.count > 0 ? padRepeater.itemAt(0) : csScanBtn
                }
                CheatSearchButton {
                    id: csValPlus
                    objectName: "csValPlus"
                    controller: leftPane.host.frameController
                    boardUnit: leftPane.host.boardUnit
                    width: csValMinus10.width
                    height: 30 * leftPane.host.boardUnit
                    boxRadius: 7 * leftPane.host.boardUnit
                    enabled: !(leftPane.host.v?.lockValue ?? false)
                    monoFont: true
                    text: leftPane.host.v?.labels?.nudgePlus1 ?? ""
                    textSize: 12
                    onActivated: leftPane.host.searchModel.nudgeValue(1)
                    KeyNavigation.up: csAlignBtn
                    KeyNavigation.left: csValMinus
                    KeyNavigation.right: csValPlus10
                    KeyNavigation.down: (leftPane.host.v?.padOpen ?? false) && padRepeater.count > 0 ? padRepeater.itemAt(0) : csScanBtn
                }
                CheatSearchButton {
                    id: csValPlus10
                    objectName: "csValPlus10"
                    controller: leftPane.host.frameController
                    boardUnit: leftPane.host.boardUnit
                    width: csValMinus10.width
                    height: 30 * leftPane.host.boardUnit
                    boxRadius: 7 * leftPane.host.boardUnit
                    enabled: !(leftPane.host.v?.lockValue ?? false)
                    monoFont: true
                    text: leftPane.host.v?.labels?.nudgePlus10 ?? ""
                    textSize: 12
                    onActivated: leftPane.host.searchModel.nudgeValue(10)
                    KeyNavigation.up: csEndianBtn
                    KeyNavigation.left: csValPlus
                    KeyNavigation.right: csKeypadToggle
                    KeyNavigation.down: (leftPane.host.v?.padOpen ?? false) && padRepeater.count > 0 ? padRepeater.itemAt(0) : csScanBtn
                }
            }

            TextField {
                id: csHiInput
                objectName: "csHiInput"
                visible: leftPane.host.v?.needsHi ?? false
                width: parent.width
                height: 46 * leftPane.host.boardUnit
                topPadding: 4 * leftPane.host.boardUnit
                bottomPadding: 4 * leftPane.host.boardUnit
                leftPadding: 10 * leftPane.host.boardUnit
                rightPadding: 10 * leftPane.host.boardUnit
                verticalAlignment: TextInput.AlignVCenter
                text: leftPane.host.v?.hiText ?? ""
                placeholderText: leftPane.host.v?.labels?.hiPlaceholder ?? ""
                color: Kit.Tokens.textStrong
                placeholderTextColor: Kit.Tokens.muted
                font.pixelSize: 14 * leftPane.host.boardUnit
                onTextEdited: leftPane.host.searchModel.setHiText(text)
                Keys.onUpPressed: (csValMinus.enabled ? csValMinus : csBase0).forceActiveFocus()
                Keys.onDownPressed: csScanBtn.forceActiveFocus()
                background: Rectangle {
                    radius: 8 * leftPane.host.boardUnit
                    color: Kit.Tokens.inputSurface
                    border.width: (csHiInput.activeFocus ? 2 : 1) * leftPane.host.boardUnit
                    border.color: csHiInput.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                }
            }
        }

        // AoB mode controls.
        Column {
            visible: leftPane.host.v?.isModeAob ?? false
            width: parent.width
            spacing: 10 * leftPane.host.boardUnit
            TextField {
                id: csAobInput
                objectName: "csAobInput"
                width: parent.width
                height: 46 * leftPane.host.boardUnit
                topPadding: 4 * leftPane.host.boardUnit
                bottomPadding: 4 * leftPane.host.boardUnit
                leftPadding: 10 * leftPane.host.boardUnit
                rightPadding: 10 * leftPane.host.boardUnit
                verticalAlignment: TextInput.AlignVCenter
                text: leftPane.host.v?.aobText ?? ""
                placeholderText: leftPane.host.v?.labels?.aobPlaceholder ?? ""
                color: Kit.Tokens.textStrong
                placeholderTextColor: Kit.Tokens.muted
                font.pixelSize: 14 * leftPane.host.boardUnit
                onTextEdited: leftPane.host.searchModel.setAobText(text)
                Keys.onUpPressed: leftPane.host.mode1.forceActiveFocus()
                Keys.onDownPressed: csRomScanBtn.forceActiveFocus()
                background: Rectangle {
                    radius: 8 * leftPane.host.boardUnit
                    color: Kit.Tokens.inputSurface
                    border.width: (csAobInput.activeFocus ? 2 : 1) * leftPane.host.boardUnit
                    border.color: csAobInput.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                }
            }
            Row {
                width: parent.width
                spacing: 8 * leftPane.host.boardUnit
                CheatSearchButton {
                    id: csRomScanBtn
                    objectName: "csRomScanBtn"
                    controller: leftPane.host.frameController
                    boardUnit: leftPane.host.boardUnit
                    width: (parent.width - 8 * leftPane.host.boardUnit) / 2
                    height: 42 * leftPane.host.boardUnit
                    text: leftPane.host.v?.labels?.romScanBtn ?? ""
                    onActivated: leftPane.host.searchModel.runRomScan()
                    KeyNavigation.up: leftPane.host.mode1
                    KeyNavigation.right: csAobKeypadBtn
                    KeyNavigation.down: (leftPane.host.v?.padOpen ?? false) && padRepeater.count > 0 ? padRepeater.itemAt(0) : csScanBtn
                }
                CheatSearchButton {
                    id: csAobKeypadBtn
                    objectName: "csAobKeypadBtn"
                    controller: leftPane.host.frameController
                    boardUnit: leftPane.host.boardUnit
                    width: csRomScanBtn.width
                    height: 42 * leftPane.host.boardUnit
                    active: leftPane.host.v?.padOpen ?? false
                    toggleTone: true
                    text: leftPane.host.v?.labels?.padToggle ?? ""
                    onActivated: leftPane.host.searchModel.togglePadKind(2)
                    KeyNavigation.up: leftPane.host.mode2
                    KeyNavigation.left: csRomScanBtn
                    KeyNavigation.right: leftPane.host.navCenterOrRight
                    KeyNavigation.down: (leftPane.host.v?.padOpen ?? false) && padRepeater.count > 0 ? padRepeater.itemAt(0) : csScanBtn
                }
            }
        }

        // Pointer mode controls.
        Column {
            visible: leftPane.host.v?.isModePointer ?? false
            width: parent.width
            spacing: 10 * leftPane.host.boardUnit
            TextField {
                id: csPtrTargetInput
                objectName: "csPtrTargetInput"
                width: parent.width
                height: 46 * leftPane.host.boardUnit
                topPadding: 4 * leftPane.host.boardUnit
                bottomPadding: 4 * leftPane.host.boardUnit
                leftPadding: 10 * leftPane.host.boardUnit
                rightPadding: 10 * leftPane.host.boardUnit
                verticalAlignment: TextInput.AlignVCenter
                text: leftPane.host.v?.ptrTargetText ?? ""
                placeholderText: leftPane.host.v?.labels?.ptrTargetPlaceholder ?? ""
                color: Kit.Tokens.textStrong
                placeholderTextColor: Kit.Tokens.muted
                font.pixelSize: 14 * leftPane.host.boardUnit
                onTextEdited: leftPane.host.searchModel.setPtrTargetText(text)
                Keys.onUpPressed: leftPane.host.mode2.forceActiveFocus()
                Keys.onDownPressed: csPtrKeypadBtn.forceActiveFocus()
                background: Rectangle {
                    radius: 8 * leftPane.host.boardUnit
                    color: Kit.Tokens.inputSurface
                    border.width: (csPtrTargetInput.activeFocus ? 2 : 1) * leftPane.host.boardUnit
                    border.color: csPtrTargetInput.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                }
            }
            Row {
                width: parent.width
                spacing: 8 * leftPane.host.boardUnit
                TextField {
                    id: csPtrMaxOffInput
                    objectName: "csPtrMaxOffInput"
                    width: parent.width - 160 * leftPane.host.boardUnit
                    height: 46 * leftPane.host.boardUnit
                    topPadding: 4 * leftPane.host.boardUnit
                    bottomPadding: 4 * leftPane.host.boardUnit
                    leftPadding: 10 * leftPane.host.boardUnit
                    rightPadding: 10 * leftPane.host.boardUnit
                    verticalAlignment: TextInput.AlignVCenter
                    text: leftPane.host.v?.ptrMaxOffText ?? ""
                    placeholderText: leftPane.host.v?.labels?.ptrMaxOffPlaceholder ?? ""
                    color: Kit.Tokens.textStrong
                    placeholderTextColor: Kit.Tokens.muted
                    font.pixelSize: 14 * leftPane.host.boardUnit
                    onTextEdited: leftPane.host.searchModel.setPtrMaxOffText(text)
                    Keys.onUpPressed: csPtrTargetInput.forceActiveFocus()
                    Keys.onDownPressed: ((leftPane.host.v?.padOpen ?? false) && padRepeater.count > 0 ? padRepeater.itemAt(0) : csScanBtn).forceActiveFocus()
                    background: Rectangle {
                        radius: 8 * leftPane.host.boardUnit
                        color: Kit.Tokens.inputSurface
                        border.width: (csPtrMaxOffInput.activeFocus ? 2 : 1) * leftPane.host.boardUnit
                        border.color: csPtrMaxOffInput.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                    }
                }
                CheatSearchButton {
                    id: csPtrKeypadBtn
                    objectName: "csPtrKeypadBtn"
                    controller: leftPane.host.frameController
                    boardUnit: leftPane.host.boardUnit
                    width: 152 * leftPane.host.boardUnit
                    height: 46 * leftPane.host.boardUnit
                    active: leftPane.host.v?.padOpen ?? false
                    toggleTone: true
                    text: leftPane.host.v?.labels?.padToggle ?? ""
                    onActivated: leftPane.host.searchModel.togglePadKind(3)
                    KeyNavigation.up: leftPane.host.mode2
                    KeyNavigation.right: leftPane.host.navCenterOrRight
                    KeyNavigation.down: (leftPane.host.v?.padOpen ?? false) && padRepeater.count > 0 ? padRepeater.itemAt(0) : csScanBtn
                }
            }
        }

        // On-screen keypad toggled via Y / UiButton::Search or Keypad button.
        Rectangle {
            id: padOverlay
            objectName: "csKeypadBox"
            visible: leftPane.host.v?.padOpen ?? false
            width: parent.width
            height: 182 * leftPane.host.boardUnit
            radius: 12 * leftPane.host.boardUnit
            color: Kit.Tokens.surface
            border.width: 1 * leftPane.host.boardUnit
            border.color: ThemeInk.hairline
            onVisibleChanged: {
                if (visible && padRepeater.count > 0) padRepeater.itemAt(0).forceActiveFocus()
                else if (!visible && !leftPane.host.mode0.activeFocus && !leftPane.host.mode1.activeFocus && !leftPane.host.mode2.activeFocus) csScanBtn.forceActiveFocus()
            }
            Grid {
                anchors.fill: parent
                anchors.margins: 8 * leftPane.host.boardUnit
                columns: 5
                columnSpacing: 6 * leftPane.host.boardUnit
                rowSpacing: 6 * leftPane.host.boardUnit
                Repeater {
                    id: padRepeater
                    model: leftPane.host.v?.padKeys?.length ?? 0
                    CheatSearchButton {
                        id: pKey
                        required property int index
                        readonly property var keyData: leftPane.host.v?.padKeys?.[pKey.index] ?? null
                        objectName: "csPadKey." + (pKey.keyData?.key ?? "")
                        controller: leftPane.host.frameController
                        boardUnit: leftPane.host.boardUnit
                        width: (padOverlay.width - 16 * leftPane.host.boardUnit - 24 * leftPane.host.boardUnit) / 5
                        height: 37 * leftPane.host.boardUnit
                        boxRadius: 6 * leftPane.host.boardUnit
                        enabled: pKey.keyData?.enabled ?? false
                        boxOpacity: pKey.enabled ? 1.0 : 0.35
                        text: pKey.keyData?.label ?? ""
                        onActivated: leftPane.host.searchModel.pressPadKey(pKey.keyData?.key ?? "")
                        Keys.onLeftPressed: (e) => {
                            const rowStart = Math.floor(pKey.index / 5) * 5
                            for (let k = pKey.index - 1; k >= rowStart; k--) {
                                const it = padRepeater.itemAt(k)
                                if (it && it.enabled) { it.forceActiveFocus(); e.accepted = true; return }
                            }
                        }
                        Keys.onRightPressed: (e) => {
                            const rowEnd = Math.min(padRepeater.count - 1, Math.floor(pKey.index / 5) * 5 + 4)
                            for (let k = pKey.index + 1; k <= rowEnd; k++) {
                                const it = padRepeater.itemAt(k)
                                if (it && it.enabled) { it.forceActiveFocus(); e.accepted = true; return }
                            }
                            leftPane.host.navCenterOrRight.forceActiveFocus()
                            e.accepted = true
                        }
                        Keys.onUpPressed: (e) => {
                            for (let k = pKey.index - 5; k >= 0; k -= 5) {
                                const it = padRepeater.itemAt(k)
                                if (it && it.enabled) { it.forceActiveFocus(); e.accepted = true; return }
                            }
                            if (leftPane.host.v?.isModeAob ?? false) csAobKeypadBtn.forceActiveFocus()
                            else if (leftPane.host.v?.isModePointer ?? false) csPtrKeypadBtn.forceActiveFocus()
                            else (csValMinus.enabled ? csValMinus : csKeypadToggle).forceActiveFocus()
                            e.accepted = true
                        }
                        Keys.onDownPressed: (e) => {
                            for (let k = pKey.index + 5; k < padRepeater.count; k += 5) {
                                const it = padRepeater.itemAt(k)
                                if (it && it.enabled) { it.forceActiveFocus(); e.accepted = true; return }
                            }
                            csScanBtn.forceActiveFocus()
                            e.accepted = true
                        }
                    }
                }
            }
        }

        // Scan / Undo primary CTA row.
        Row {
            width: parent.width
            spacing: 8 * leftPane.host.boardUnit
            CheatSearchButton {
                id: csScanBtn
                objectName: "csScanBtn"
                controller: leftPane.host.frameController
                boardUnit: leftPane.host.boardUnit
                width: (leftPane.host.v?.canUndo ?? false) ? (parent.width - 128 * leftPane.host.boardUnit) : parent.width
                height: 46 * leftPane.host.boardUnit
                boxRadius: 23 * leftPane.host.boardUnit
                primary: true
                text: leftPane.host.v?.labels?.scanCta ?? ""
                textWeight: Font.DemiBold
                onActivated: leftPane.host.searchModel.runScan()
                KeyNavigation.up: (leftPane.host.v?.padOpen ?? false) && padRepeater.count > 0 ? padRepeater.itemAt(0) : ((leftPane.host.v?.isModeValue ?? true) ? (csValMinus10.enabled ? csValMinus10 : csBase0) : ((leftPane.host.v?.isModeAob ?? false) ? csRomScanBtn : csPtrKeypadBtn))
                KeyNavigation.right: (leftPane.host.v?.canUndo ?? false) ? csUndoBtn : leftPane.host.navCenterOrRight
            }
            CheatSearchButton {
                id: csUndoBtn
                objectName: "csUndoBtn"
                controller: leftPane.host.frameController
                boardUnit: leftPane.host.boardUnit
                visible: leftPane.host.v?.canUndo ?? false
                width: 120 * leftPane.host.boardUnit
                height: 46 * leftPane.host.boardUnit
                boxRadius: 23 * leftPane.host.boardUnit
                text: leftPane.host.v?.labels?.undoBtn ?? ""
                onActivated: leftPane.host.searchModel.undoScan()
                KeyNavigation.up: csKeypadToggle
                KeyNavigation.left: csScanBtn
                KeyNavigation.right: leftPane.host.navCenterOrRight
            }
        }
    }
}
