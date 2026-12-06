pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.App

// Controllers sub-view 3: dual analog vector oscilloscopes, digital switch matrix, and rumble tester.
Rectangle {
    id: testerView
    objectName: "ctrlTesterView"
    required property var host

    visible: testerView.host.subIndex === 3
    radius: 20 * testerView.host.px
    color: ThemeInk.glass
    border.width: 1 * testerView.host.px
    border.color: ThemeInk.hairline

    // Live analog stick vector oscilloscope with circular deadzone boundary ring and live vector dot.
    component StickScope: Rectangle {
        id: scope
        required property string title
        required property string coordsLine
        required property string deadzoneLine
        required property real stickX
        required property real stickY
        required property real deadzone
        required property bool activeAxis
        required property real px

        radius: 16 * scope.px
        color: ThemeInk.rowSurface
        border.width: 1 * scope.px
        border.color: ThemeInk.hairline

        Column {
            anchors.centerIn: parent
            spacing: 12 * scope.px

            CardLine {
                anchors.horizontalCenter: parent.horizontalCenter
                unit: scope.px
                boardLine: true
                text: scope.title
                size: 16
                weight: Font.DemiBold
                color: Kit.Tokens.text
            }

            Rectangle {
                id: dial
                anchors.horizontalCenter: parent.horizontalCenter
                width: 170 * scope.px
                height: 170 * scope.px
                radius: 85 * scope.px
                color: Kit.Tokens.surface
                border.width: 2 * scope.px
                border.color: ThemeInk.hairline

                Rectangle { anchors.centerIn: parent; width: parent.width - 12 * scope.px; height: 1 * scope.px; color: ThemeInk.hairline }
                Rectangle { anchors.centerIn: parent; width: 1 * scope.px; height: parent.height - 12 * scope.px; color: ThemeInk.hairline }

                // Deadzone ring.
                Rectangle {
                    anchors.centerIn: parent
                    width: Math.max(12 * scope.px, dial.width * Math.min(0.95, Math.max(0.05, scope.deadzone)))
                    height: width
                    radius: width / 2
                    color: Qt.alpha(ThemeInk.attention, 0.14)
                    border.width: 1.5 * scope.px
                    border.color: ThemeInk.attention
                }

                // Live vector dot.
                Rectangle {
                    width: 16 * scope.px
                    height: 16 * scope.px
                    radius: 8 * scope.px
                    color: scope.activeAxis ? ThemeInk.success : Kit.Tokens.accent
                    x: dial.width / 2 + Math.max(-1, Math.min(1, scope.stickX)) * (dial.width / 2 - 10 * scope.px) - width / 2
                    y: dial.height / 2 + Math.max(-1, Math.min(1, scope.stickY)) * (dial.height / 2 - 10 * scope.px) - height / 2
                }
            }

            CardLine {
                anchors.horizontalCenter: parent.horizontalCenter
                unit: scope.px
                boardLine: true
                text: scope.coordsLine
                size: 13
                family: Kit.Tokens.faceCode
                color: Kit.Tokens.muted
            }

            CardLine {
                anchors.horizontalCenter: parent.horizontalCenter
                unit: scope.px
                boardLine: true
                text: scope.deadzoneLine
                size: 12
                color: scope.activeAxis ? ThemeInk.success : ThemeInk.dim
            }
        }
    }

    Column {
        anchors.fill: parent
        anchors.margins: 24 * testerView.host.px
        spacing: 18 * testerView.host.px

        Item {
            width: parent.width
            height: 54 * testerView.host.px
            Column {
                anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter; spacing: 4 * testerView.host.px
                CardLine { unit: testerView.host.px; boardLine: true; text: testerView.host.ui.testerTitle ?? ""; size: 26; weight: Font.Bold; color: Kit.Tokens.text }
                CardLine { unit: testerView.host.px; boardLine: true; text: testerView.host.ui.testerSubtitle ?? ""; size: 14; color: ThemeInk.dim }
            }
            Row {
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; spacing: 10 * testerView.host.px
                Rectangle {
                    objectName: "ctrlTesterSeatBtn"
                    width: tsLbl.implicitWidth + 24 * testerView.host.px; height: 38 * testerView.host.px; radius: 19 * testerView.host.px
                    color: (testerView.host.testerInfo.focusedIndex ?? -1) === 0 ? Kit.Tokens.surfaceRaised : ThemeInk.rowSurface
                    border.width: (testerView.host.testerInfo.focusedIndex ?? -1) === 0 ? 2 * testerView.host.px : 1 * testerView.host.px
                    border.color: Kit.Tokens.accent
                    CardLine { id: tsLbl; anchors.centerIn: parent; unit: testerView.host.px; boardLine: true; text: testerView.host.testerInfo.seatLabel ?? ""; size: 14; weight: Font.Bold; color: Kit.Tokens.text }
                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: testerView.host.settings.bindingStepTesterSeat() }
                }
                Rectangle {
                    width: rmStatus.implicitWidth + 22 * testerView.host.px; height: 38 * testerView.host.px; radius: 19 * testerView.host.px
                    color: ThemeInk.rowSurface; border.width: 1 * testerView.host.px; border.color: ThemeInk.hairline
                    CardLine {
                        id: rmStatus; anchors.centerIn: parent; unit: testerView.host.px; boardLine: true
                        text: testerView.host.testerInfo.rumblePill ?? ""
                        size: 13; color: testerView.host.testerInfo.rumbleEnabled === true ? ThemeInk.success : ThemeInk.dim
                    }
                }
            }
        }

        // Dual Vector Scopes.
        Row {
            width: parent.width
            height: 290 * testerView.host.px
            spacing: 18 * testerView.host.px

            StickScope {
                objectName: "ctrlLeftStickScope"
                width: (parent.width - 18 * testerView.host.px) / 2
                height: parent.height
                px: testerView.host.px
                title: testerView.host.ui.leftStickTitle ?? ""
                coordsLine: testerView.host.testerInfo.leftCoords ?? ""
                deadzoneLine: testerView.host.testerInfo.leftDeadzoneLine ?? ""
                stickX: testerView.host.leftStickX !== 0 ? testerView.host.leftStickX : (testerView.host.testerInfo.lx ?? 0)
                stickY: testerView.host.leftStickY !== 0 ? testerView.host.leftStickY : (testerView.host.testerInfo.ly ?? 0)
                deadzone: testerView.host.testerInfo.deadzone ?? 0.25
                activeAxis: testerView.host.testerInfo.leftActive === true || Math.hypot(stickX, stickY) > deadzone
            }

            StickScope {
                objectName: "ctrlRightStickScope"
                width: (parent.width - 18 * testerView.host.px) / 2
                height: parent.height
                px: testerView.host.px
                title: testerView.host.ui.rightStickTitle ?? ""
                coordsLine: testerView.host.testerInfo.rightCoords ?? ""
                deadzoneLine: testerView.host.testerInfo.rightDeadzoneLine ?? ""
                stickX: testerView.host.rightStickX !== 0 ? testerView.host.rightStickX : (testerView.host.testerInfo.rx ?? 0)
                stickY: testerView.host.rightStickY !== 0 ? testerView.host.rightStickY : (testerView.host.testerInfo.ry ?? 0)
                deadzone: testerView.host.testerInfo.deadzone ?? 0.25
                activeAxis: testerView.host.testerInfo.rightActive === true || Math.hypot(stickX, stickY) > deadzone
            }
        }

        // Digital Switch Matrix + Rumble Motor Tester.
        Row {
            width: parent.width
            height: parent.height - 390 * testerView.host.px
            spacing: 18 * testerView.host.px

            Rectangle {
                objectName: "ctrlSwitchMatrix"
                width: parent.width * 0.58
                height: parent.height
                radius: 16 * testerView.host.px
                color: ThemeInk.rowSurface
                border.width: 1 * testerView.host.px
                border.color: ThemeInk.hairline

                Column {
                    anchors.fill: parent
                    anchors.margins: 16 * testerView.host.px
                    spacing: 12 * testerView.host.px
                    CardLine { unit: testerView.host.px; boardLine: true; text: testerView.host.ui.matrixHeading ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.dim }

                    Grid {
                        width: parent.width
                        columns: 4
                        columnSpacing: 8 * testerView.host.px
                        rowSpacing: 8 * testerView.host.px
                        Repeater {
                            model: testerView.host.testerButtons
                            Rectangle {
                                id: swCell
                                required property int index
                                required property var modelData
                                readonly property bool isOn: ((testerView.host.testerInfo.held ?? 0) & (1 << (swCell.modelData.bit ?? 0))) !== 0
                                objectName: "ctrlSwitch." + swCell.index
                                width: (parent.width - 24 * testerView.host.px) / 4
                                height: 44 * testerView.host.px
                                radius: 10 * testerView.host.px
                                color: swCell.isOn ? ThemeInk.success : Kit.Tokens.surfaceRaised
                                border.width: 1 * testerView.host.px
                                border.color: swCell.isOn ? ThemeInk.success : ThemeInk.hairline
                                CardLine {
                                    anchors.centerIn: parent; unit: testerView.host.px; boardLine: true
                                    text: swCell.modelData.label ?? ""
                                    size: 14; weight: Font.Bold
                                    color: swCell.isOn ? Kit.Tokens.overAccent : Kit.Tokens.text
                                }
                            }
                        }
                    }
                }
            }

            Rectangle {
                objectName: "ctrlRumblePanel"
                width: parent.width - parent.width * 0.58 - 18 * testerView.host.px
                height: parent.height
                radius: 16 * testerView.host.px
                color: ThemeInk.rowSurface
                border.width: 1 * testerView.host.px
                border.color: ThemeInk.hairline

                Column {
                    anchors.fill: parent
                    anchors.margins: 16 * testerView.host.px
                    spacing: 12 * testerView.host.px
                    Row {
                        spacing: 8 * testerView.host.px
                        CardLine { unit: testerView.host.px; boardLine: true; text: testerView.host.ui.motorsHeading ?? ""; size: 12; weight: Font.Bold; color: ThemeInk.dim }
                        Rectangle {
                            width: 68 * testerView.host.px; height: 20 * testerView.host.px; radius: 10 * testerView.host.px; color: ThemeInk.attentionFill
                            CardLine { anchors.centerIn: parent; unit: testerView.host.px; boardLine: true; text: testerView.host.ui.plannedBadge ?? ""; size: 11; weight: Font.Bold; color: ThemeInk.attention }
                        }
                    }

                    Rectangle {
                        objectName: "ctrlRumbleStrong"
                        width: parent.width; height: 46 * testerView.host.px; radius: 12 * testerView.host.px
                        color: Kit.Tokens.surfaceRaised
                        border.width: (testerView.host.testerInfo.focusedIndex ?? -1) === 1 ? 2 * testerView.host.px : 1 * testerView.host.px
                        border.color: (testerView.host.testerInfo.focusedIndex ?? -1) === 1 ? Kit.Tokens.accent : ThemeInk.hairline
                        opacity: testerView.host.testerInfo.rumbleEnabled === true ? 1.0 : 0.45
                        CardLine { anchors.centerIn: parent; unit: testerView.host.px; boardLine: true; text: testerView.host.ui.strongMotorBtn ?? ""; size: 13; weight: Font.DemiBold; color: Kit.Tokens.text }
                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; enabled: testerView.host.testerInfo.rumbleEnabled === true; onClicked: testerView.host.settings.bindingTestRumble(testerView.host.ui.strongKey ?? "") }
                    }

                    Rectangle {
                        objectName: "ctrlRumbleWeak"
                        width: parent.width; height: 46 * testerView.host.px; radius: 12 * testerView.host.px
                        color: Kit.Tokens.surfaceRaised
                        border.width: (testerView.host.testerInfo.focusedIndex ?? -1) === 2 ? 2 * testerView.host.px : 1 * testerView.host.px
                        border.color: (testerView.host.testerInfo.focusedIndex ?? -1) === 2 ? Kit.Tokens.accent : ThemeInk.hairline
                        opacity: testerView.host.testerInfo.rumbleEnabled === true ? 1.0 : 0.45
                        CardLine { anchors.centerIn: parent; unit: testerView.host.px; boardLine: true; text: testerView.host.ui.weakMotorBtn ?? ""; size: 13; weight: Font.DemiBold; color: Kit.Tokens.text }
                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; enabled: testerView.host.testerInfo.rumbleEnabled === true; onClicked: testerView.host.settings.bindingTestRumble(testerView.host.ui.weakKey ?? "") }
                    }

                    CardLine {
                        width: parent.width; unit: testerView.host.px
                        text: (testerView.host.testerInfo.lastRumbleTest ?? "").length > 0 ? testerView.host.testerInfo.lastRumbleTest : (testerView.host.testerInfo.rumbleEnabled === true ? "" : (testerView.host.ui.motorsDisabledHint ?? ""))
                        size: 13; color: Kit.Tokens.accent; wrapMode: Text.WordWrap
                    }
                }
            }
        }
    }
}
