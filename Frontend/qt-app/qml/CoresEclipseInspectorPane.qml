pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.App

// Pane 3 (Right) of CoresEclipse: core provenance, SHA-256, inline core options, and firmware/BIOS checklist.
Rectangle {
    id: rightPane
    objectName: "coresInspectorPane"
    required property var host

    radius: 20 * rightPane.host.unit
    color: ThemeInk.glass
    border.width: 1 * rightPane.host.unit
    border.color: ThemeInk.hairline

    Flickable {
        anchors.fill: parent
        anchors.margins: 18 * rightPane.host.unit
        clip: true
        contentWidth: width
        contentHeight: inspectorCol.implicitHeight
        boundsBehavior: Flickable.StopAtBounds

        Column {
            id: inspectorCol
            width: parent.width
            spacing: 12 * rightPane.host.unit

            Item {
                width: parent.width
                height: 28 * rightPane.host.unit
                CardLine {
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    unit: rightPane.host.unit
                    boardLine: true
                    text: rightPane.host.labels?.detailsHeading ?? ""
                    size: 13
                    weight: Font.DemiBold
                    spacing: 1.4
                    color: Kit.Tokens.muted
                }
                Rectangle {
                    visible: (rightPane.host.inspector?.trustBadge ?? "").length > 0
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    height: 24 * rightPane.host.unit
                    width: trustTxt.implicitWidth + 16 * rightPane.host.unit
                    radius: 12 * rightPane.host.unit
                    color: rightPane.host.inspector?.trustOk === true ? ThemeInk.successFill : ThemeInk.attentionFill
                    CardLine {
                        id: trustTxt
                        objectName: "inspectorTrustBadge"
                        anchors.centerIn: parent
                        unit: rightPane.host.unit
                        boardLine: true
                        text: rightPane.host.inspector?.trustBadge ?? ""
                        size: 12
                        weight: Font.DemiBold
                        color: rightPane.host.inspector?.trustOk === true ? Kit.Tokens.success : Kit.Tokens.attention
                    }
                }
            }

            // Provenance & SHA-256 summary card.
            Rectangle {
                width: parent.width
                height: metaCol.implicitHeight + 22 * rightPane.host.unit
                radius: 14 * rightPane.host.unit
                color: Kit.Tokens.surfaceRaised
                border.width: 1 * rightPane.host.unit
                border.color: ThemeInk.hairline
                Column {
                    id: metaCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 11 * rightPane.host.unit
                    spacing: 7 * rightPane.host.unit

                    Row {
                        width: parent.width
                        spacing: 6 * rightPane.host.unit
                        CardLine {
                            objectName: "inspectorCoreName"
                            anchors.verticalCenter: parent.verticalCenter
                            width: Math.min(implicitWidth, parent.width - (inspCoreSym.visible ? inspCoreSym.width + parent.spacing : 0))
                            unit: rightPane.host.unit
                            boardLine: true
                            text: rightPane.host.inspector?.name ?? ""
                            size: 17
                            weight: Font.Bold
                            color: Kit.Tokens.textStrong
                            elide: Text.ElideRight
                        }
                        CoreSymbol {
                            id: inspCoreSym
                            objectName: "inspectorCoreSymbol"
                            anchors.verticalCenter: parent.verticalCenter
                            name: rightPane.host.inspector?.name ?? ""
                            libretro: rightPane.host.inspector?.libretro === true
                            unit: rightPane.host.unit
                            side: 15
                            fallbackInk: Kit.Tokens.textStrong
                            cut: Kit.Tokens.surfaceRaised
                        }
                    }
                    CardLine {
                        width: parent.width
                        unit: rightPane.host.unit
                        boardLine: true
                        text: rightPane.host.inspector?.licenceLine ?? ""
                        size: 13
                        color: Kit.Tokens.muted
                        elide: Text.ElideRight
                    }
                    CardLine {
                        width: parent.width
                        unit: rightPane.host.unit
                        boardLine: true
                        text: rightPane.host.inspector?.buildLine ?? ""
                        size: 13
                        family: Kit.Tokens.faceCode
                        color: ThemeInk.body
                        elide: Text.ElideRight
                    }
                    CardLine {
                        objectName: "inspectorSha256"
                        width: parent.width
                        unit: rightPane.host.unit
                        boardLine: true
                        text: rightPane.host.inspector?.shaLine ?? ""
                        size: 13
                        family: Kit.Tokens.faceCode
                        color: Kit.Tokens.coronaColor
                        elide: Text.ElideRight
                    }
                    CardLine {
                        visible: (rightPane.host.inspector?.sandboxPerms ?? "").length > 0
                        width: parent.width
                        unit: rightPane.host.unit
                        boardLine: true
                        text: rightPane.host.inspector?.sandboxPerms ?? ""
                        size: 12
                        color: Kit.Tokens.muted
                        wrapMode: Text.WordWrap
                    }
                }
            }

            // Inline Verify Hash, Roll Back, Open Folder, Remove actions.
            Flow {
                width: parent.width
                spacing: 8 * rightPane.host.unit
                CoresEclipseActionPill {
                    objectName: "inspectorVerifyBtn"
                    unit: rightPane.host.unit
                    visible: rightPane.host.inspector?.canVerify === true
                    label: rightPane.host.labels?.verifyHashBtn ?? ""
                    onTriggered: rightPane.host.tool.eclipseActCode(5, rightPane.host.inspector?.key ?? "")
                }
                CoresEclipseActionPill {
                    objectName: "inspectorRollbackBtn"
                    unit: rightPane.host.unit
                    visible: rightPane.host.inspector?.hasRollback === true
                    label: rightPane.host.labels?.rollbackBtn ?? ""
                    onTriggered: rightPane.host.tool.eclipseActCode(6, rightPane.host.inspector?.key ?? "")
                }
                CoresEclipseActionPill {
                    objectName: "inspectorOpenFolderBtn"
                    unit: rightPane.host.unit
                    visible: (rightPane.host.inspector?.binaryFolder ?? "").length > 0
                    label: rightPane.host.labels?.openFolderBtn ?? ""
                    onTriggered: rightPane.host.tool.eclipseActCode(7, rightPane.host.inspector?.key ?? "")
                }
                CoresEclipseActionPill {
                    objectName: "inspectorRemoveBtn"
                    unit: rightPane.host.unit
                    visible: rightPane.host.inspector?.canRemove === true
                    danger: true
                    label: rightPane.host.labels?.removePill ?? ""
                    onTriggered: rightPane.host.tool.eclipseActCode(3, rightPane.host.inspector?.key ?? "")
                }
            }

            // Inline Core Options section.
            Item {
                width: parent.width
                height: 36 * rightPane.host.unit
                CardLine {
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    unit: rightPane.host.unit
                    boardLine: true
                    text: rightPane.host.inspector?.optionsHeading ?? ""
                    size: 13
                    weight: Font.DemiBold
                    spacing: 1.4
                    color: Kit.Tokens.muted
                }
                CoresEclipseActionPill {
                    objectName: "inspectorCoreOptionsBtn"
                    unit: rightPane.host.unit
                    visible: (rightPane.host.inspector?.key ?? "").length > 0
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    label: rightPane.host.labels?.coreOptionsBtn ?? ""
                    onTriggered: rightPane.host.tool.eclipseActCode(13, rightPane.host.inspector?.key ?? "")
                }
            }

            CardLine {
                visible: (rightPane.host.inspector?.options?.length ?? 0) === 0
                width: parent.width
                unit: rightPane.host.unit
                boardLine: true
                text: rightPane.host.inspector?.optionsEmptyNote ?? ""
                size: 13
                color: ThemeInk.dim
                wrapMode: Text.WordWrap
            }

            Column {
                objectName: "inspectorOptionsList"
                width: parent.width
                spacing: 6 * rightPane.host.unit
                Repeater {
                    model: rightPane.host.inspector?.options ?? []
                    Rectangle {
                        id: optRow
                        required property int index
                        required property var modelData
                        objectName: "coreOptionRow." + optRow.index
                        width: parent.width
                        height: 42 * rightPane.host.unit
                        radius: 10 * rightPane.host.unit
                        color: Kit.Tokens.inputSurface
                        border.width: 1 * rightPane.host.unit
                        border.color: ThemeInk.hairline
                        CardLine {
                            anchors.left: parent.left
                            anchors.leftMargin: 12 * rightPane.host.unit
                            anchors.right: optBadge.left
                            anchors.rightMargin: 8 * rightPane.host.unit
                            anchors.verticalCenter: parent.verticalCenter
                            unit: rightPane.host.unit
                            boardLine: true
                            text: optRow.modelData.label ?? ""
                            size: 14
                            weight: Font.Medium
                            color: Kit.Tokens.textStrong
                            elide: Text.ElideRight
                        }
                        Rectangle {
                            id: optBadge
                            anchors.right: parent.right
                            anchors.rightMargin: 10 * rightPane.host.unit
                            anchors.verticalCenter: parent.verticalCenter
                            height: 26 * rightPane.host.unit
                            width: optValTxt.implicitWidth + 18 * rightPane.host.unit
                            radius: 13 * rightPane.host.unit
                            color: optRow.modelData.isSwitch && optRow.modelData.isOn ? ThemeInk.successFill : ThemeInk.attentionFill
                            CardLine {
                                id: optValTxt
                                objectName: "coreOptionValue." + optRow.index
                                anchors.centerIn: parent
                                unit: rightPane.host.unit
                                boardLine: true
                                text: optRow.modelData.valuePill ?? ""
                                size: 12
                                weight: Font.DemiBold
                                color: optRow.modelData.isSwitch && optRow.modelData.isOn ? Kit.Tokens.success : Kit.Tokens.coronaColor
                            }
                        }
                        MouseArea {
                            anchors.fill: parent
                            enabled: optRow.modelData.locked !== true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: rightPane.host.tool.eclipseActCode(8, optRow.modelData.key ?? "")
                        }
                    }
                }
            }

            // Inline Firmware / BIOS section.
            Item {
                width: parent.width
                height: 30 * rightPane.host.unit
                CardLine {
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    unit: rightPane.host.unit
                    boardLine: true
                    text: rightPane.host.labels?.firmwareHeading ?? ""
                    size: 13
                    weight: Font.DemiBold
                    spacing: 1.4
                    color: Kit.Tokens.muted
                }
                Row {
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 6 * rightPane.host.unit
                    CoresEclipseActionPill {
                        objectName: "inspectorFwCheckBtn"
                        unit: rightPane.host.unit
                        label: rightPane.host.labels?.checkAgainBtn ?? ""
                        onTriggered: rightPane.host.tool.eclipseActCode(9, "")
                    }
                    CoresEclipseActionPill {
                        objectName: "inspectorFwFolderBtn"
                        unit: rightPane.host.unit
                        visible: (rightPane.host.inspector?.firmwareFolder ?? "").length > 0
                        label: rightPane.host.labels?.openFolderBtn ?? ""
                        onTriggered: rightPane.host.tool.eclipseActCode(10, "")
                    }
                }
            }

            CardLine {
                visible: (rightPane.host.inspector?.firmware?.length ?? 0) === 0
                width: parent.width
                unit: rightPane.host.unit
                boardLine: true
                text: rightPane.host.inspector?.firmwareEmptyNote ?? ""
                size: 13
                color: ThemeInk.dim
                wrapMode: Text.WordWrap
            }

            Column {
                objectName: "inspectorFirmwareList"
                width: parent.width
                spacing: 6 * rightPane.host.unit
                Repeater {
                    model: rightPane.host.inspector?.firmware ?? []
                    Rectangle {
                        id: fwRow
                        required property int index
                        required property var modelData
                        objectName: "coreFirmwareRow." + fwRow.index
                        width: parent.width
                        height: 54 * rightPane.host.unit
                        radius: 10 * rightPane.host.unit
                        color: Kit.Tokens.inputSurface
                        border.width: 1 * rightPane.host.unit
                        border.color: fwRow.modelData.missing === true ? Kit.Tokens.error : ThemeInk.hairline
                        Column {
                            anchors.left: parent.left
                            anchors.leftMargin: 12 * rightPane.host.unit
                            anchors.right: fwPill.left
                            anchors.rightMargin: 8 * rightPane.host.unit
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 2 * rightPane.host.unit
                            CardLine {
                                width: parent.width
                                unit: rightPane.host.unit
                                boardLine: true
                                text: fwRow.modelData.file ?? ""
                                size: 13
                                weight: Font.DemiBold
                                family: Kit.Tokens.faceCode
                                color: Kit.Tokens.textStrong
                                elide: Text.ElideRight
                            }
                            CardLine {
                                width: parent.width
                                unit: rightPane.host.unit
                                boardLine: true
                                text: fwRow.modelData.note ?? ""
                                size: 12
                                color: Kit.Tokens.muted
                                elide: Text.ElideRight
                            }
                        }
                        Rectangle {
                            id: fwPill
                            anchors.right: parent.right
                            anchors.rightMargin: 10 * rightPane.host.unit
                            anchors.verticalCenter: parent.verticalCenter
                            height: 24 * rightPane.host.unit
                            width: fwStatTxt.implicitWidth + 14 * rightPane.host.unit
                            radius: 12 * rightPane.host.unit
                            color: fwRow.modelData.ok === true ? ThemeInk.successFill : (fwRow.modelData.missing === true ? ThemeInk.errorFill : Kit.Tokens.surfaceRaised)
                            CardLine {
                                id: fwStatTxt
                                objectName: "coreFirmwareStatus." + fwRow.index
                                anchors.centerIn: parent
                                unit: rightPane.host.unit
                                boardLine: true
                                text: fwRow.modelData.status ?? ""
                                size: 11
                                weight: Font.DemiBold
                                color: fwRow.modelData.ok === true ? Kit.Tokens.success : (fwRow.modelData.missing === true ? Kit.Tokens.error : Kit.Tokens.muted)
                            }
                        }
                    }
                }
            }
        }
    }
}
