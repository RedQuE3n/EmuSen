pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit

// Right Packages Library inspector: notice banner, package facts, inline soft-patch layers, and action tiles.
Item {
    id: inspectorWrap
    required property var host

    component InlineToolPill: Rectangle {
        id: toolPill
        required property string label
        required property int actCode
        height: 30 * inspectorWrap.host.unit
        width: toolTxt.implicitWidth + 18 * inspectorWrap.host.unit
        radius: 15 * inspectorWrap.host.unit
        color: inspectorWrap.host.groundColor
        border.width: 1 * inspectorWrap.host.unit
        border.color: inspectorWrap.host.outlineColor
        CardLine {
            id: toolTxt
            anchors.centerIn: parent
            unit: inspectorWrap.host.unit
            boardLine: true
            size: 13
            weight: Font.Medium
            color: inspectorWrap.host.inkColor
            text: toolPill.label
        }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: inspectorWrap.host.tool.eclipseActCode(toolPill.actCode, "")
        }
    }

    Flickable {
        id: rightFlick
        objectName: "rightInspectorFlick"
        readonly property var host: inspectorWrap.host
        x: 1196 * rightFlick.host.unit
        y: 218 * rightFlick.host.unit
        width: 636 * rightFlick.host.unit
        height: 882 * rightFlick.host.unit
        clip: true
        contentWidth: width
        contentHeight: rightColumn.implicitHeight
        boundsBehavior: Flickable.StopAtBounds

    Column {
        id: rightColumn
        objectName: "rightInspector"
        width: parent.width
        spacing: 14 * rightFlick.host.unit

        Rectangle {
            objectName: "noticeBanner"
            visible: (rightFlick.host.view?.noticeText ?? "").length > 0
            width: parent.width
            height: 52 * rightFlick.host.unit
            radius: 16 * rightFlick.host.unit
            color: Qt.alpha(rightFlick.host.roseColor, 0.12)
            border.width: 1.5 * rightFlick.host.unit
            border.color: rightFlick.host.roseColor
            CardLine {
                x: 20 * rightFlick.host.unit
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - 40 * rightFlick.host.unit
                elide: Text.ElideRight
                unit: rightFlick.host.unit
                boardLine: true
                size: 15
                weight: Font.Medium
                color: rightFlick.host.roseColor
                text: rightFlick.host.view?.noticeText ?? ""
            }
        }

        Rectangle {
            id: inspectorCard
            objectName: "inspectorCard"
            width: parent.width
            height: inspectorCol.height + 48 * rightFlick.host.unit
            radius: 22 * rightFlick.host.unit
            color: rightFlick.host.surfaceColor
            border.width: 1 * rightFlick.host.unit
            border.color: rightFlick.host.hairlineColor

            Column {
                id: inspectorCol
                x: 26 * rightFlick.host.unit
                y: 24 * rightFlick.host.unit
                width: 584 * rightFlick.host.unit
                spacing: 14 * rightFlick.host.unit

                Row {
                    spacing: 10 * rightFlick.host.unit
                    Item {
                        width: 15 * rightFlick.host.unit
                        height: 15 * rightFlick.host.unit
                        anchors.verticalCenter: parent.verticalCenter
                        Rectangle {
                            anchors.centerIn: parent
                            width: 22 * rightFlick.host.unit
                            height: 22 * rightFlick.host.unit
                            radius: 11 * rightFlick.host.unit
                            color: Qt.alpha(Kit.Tokens.glowColor, 0.3)
                        }
                        Rectangle {
                            anchors.fill: parent
                            radius: 7.5 * rightFlick.host.unit
                            color: rightFlick.host.roseColor
                            border.width: 1 * rightFlick.host.unit
                            border.color: Qt.alpha(rightFlick.host.inkColor, 0.5)
                        }
                    }
                    CardLine {
                        objectName: "inspectorEyebrow"
                        anchors.verticalCenter: parent.verticalCenter
                        unit: rightFlick.host.unit
                        boardLine: true
                        size: 13
                        weight: Font.DemiBold
                        spacing: 2.08
                        capitalization: Font.AllUppercase
                        color: rightFlick.host.roseColor
                        text: rightFlick.host.view?.inspector?.eyebrow ?? ""
                    }
                }

                CardLine {
                    objectName: "inspectorTitle"
                    width: parent.width
                    unit: rightFlick.host.unit
                    boardLine: true
                    boardLineHeight: 38.88
                    size: 36
                    weight: Font.DemiBold
                    elide: Text.ElideRight
                    color: rightFlick.host.inkColor
                    text: rightFlick.host.view?.inspector?.title ?? ""
                }

                CardLine {
                    objectName: "inspectorPath"
                    width: parent.width
                    unit: rightFlick.host.unit
                    boardLine: true
                    size: 14
                    weight: Font.Normal
                    family: Kit.Tokens.faceCode
                    elide: Text.ElideMiddle
                    color: rightFlick.host.mutedColor
                    text: rightFlick.host.view?.inspector?.path ?? ""
                }

                Grid {
                    id: kvGrid
                    columns: 2
                    columnSpacing: 10 * rightFlick.host.unit
                    rowSpacing: 10 * rightFlick.host.unit
                    width: parent.width

                    Repeater {
                        model: rightFlick.host.view?.inspector?.kv
                        Rectangle {
                            id: kvCard
                            required property var modelData
                            width: 287 * rightFlick.host.unit
                            height: 72 * rightFlick.host.unit
                            radius: 14 * rightFlick.host.unit
                            color: rightFlick.host.groundColor
                            border.width: 1 * rightFlick.host.unit
                            border.color: rightFlick.host.hairlineColor

                            Column {
                                x: 15 * rightFlick.host.unit
                                y: 13 * rightFlick.host.unit
                                width: 257 * rightFlick.host.unit
                                spacing: 4 * rightFlick.host.unit
                                CardLine {
                                    unit: rightFlick.host.unit
                                    boardLine: true
                                    size: 13.5
                                    weight: Font.Normal
                                    color: rightFlick.host.dimColor
                                    text: kvCard.modelData.k ?? ""
                                }
                                CardLine {
                                    width: parent.width
                                    elide: Text.ElideRight
                                    unit: rightFlick.host.unit
                                    boardLine: true
                                    size: 17.5
                                    weight: Font.DemiBold
                                    color: kvCard.modelData.warn === true ? rightFlick.host.roseColor : rightFlick.host.inkColor
                                    text: kvCard.modelData.v ?? ""
                                }
                            }
                        }
                    }
                }

                Item {
                    id: ctaRow
                    objectName: "openPackagePageCta"
                    width: parent.width
                    height: 56 * rightFlick.host.unit
                    visible: rightFlick.host.view?.inspector?.hasEntry === true

                    Kit.FocusRing {
                        anchors.fill: parent
                        visible: rightFlick.host.view?.ctaFocused === true
                        radius: 28 * rightFlick.host.unit
                        gap: 3 * rightFlick.host.unit
                        thickness: 2.5 * rightFlick.host.unit
                        bandRadius: 33.5 * rightFlick.host.unit
                        glowColor: Qt.alpha(Kit.Tokens.glowColor, 0.42)
                        glowBlur: 36 * rightFlick.host.unit
                        glowSpread: 7 * rightFlick.host.unit
                        pixelScale: rightFlick.host.pixelScale
                    }

                    Rectangle {
                        anchors.fill: parent
                        radius: 28 * rightFlick.host.unit
                        color: rightFlick.host.raisedColor
                        border.width: 1.5 * rightFlick.host.unit
                        border.color: Qt.alpha(rightFlick.host.coronaColor, 0.5)

                        Row {
                            x: 12 * rightFlick.host.unit
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 12 * rightFlick.host.unit

                            Rectangle {
                                width: 32 * rightFlick.host.unit
                                height: 32 * rightFlick.host.unit
                                radius: 16 * rightFlick.host.unit
                                color: rightFlick.host.coronaColor
                                CardLine {
                                    anchors.centerIn: parent
                                    unit: rightFlick.host.unit
                                    boardLine: true
                                    size: 15
                                    weight: Font.Bold
                                    color: rightFlick.host.groundColor
                                    text: rightFlick.host.view?.ctaKey ?? ""
                                }
                            }

                            CardLine {
                                anchors.verticalCenter: parent.verticalCenter
                                unit: rightFlick.host.unit
                                boardLine: true
                                size: 17.5
                                weight: Font.DemiBold
                                color: rightFlick.host.inkColor
                                text: rightFlick.host.view?.ctaLabel ?? ""
                            }
                        }

                        CardLine {
                            anchors.right: parent.right
                            anchors.rightMargin: 18 * rightFlick.host.unit
                            anchors.verticalCenter: parent.verticalCenter
                            unit: rightFlick.host.unit
                            boardLine: true
                            size: 14.5
                            weight: Font.Normal
                            color: rightFlick.host.mutedColor
                            text: rightFlick.host.view?.ctaHint ?? ""
                        }

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: rightFlick.host.tool.eclipseActCode(0, rightFlick.host.emptyText)
                        }
                    }
                }
            }
        }

        // Inline Soft-Patch Layers workbench panel directly inside the 3-pane Packages screen.
        Rectangle {
            id: inlineLayersCard
            objectName: "inlineLayersCard"
            visible: rightFlick.host.view?.inspector?.hasEntry === true
            width: parent.width
            height: inlineLayersCol.implicitHeight + 36 * rightFlick.host.unit
            radius: 22 * rightFlick.host.unit
            color: rightFlick.host.surfaceColor
            border.width: 1 * rightFlick.host.unit
            border.color: rightFlick.host.hairlineColor

            Column {
                id: inlineLayersCol
                x: 24 * rightFlick.host.unit
                y: 18 * rightFlick.host.unit
                width: 588 * rightFlick.host.unit
                spacing: 10 * rightFlick.host.unit

                Flow {
                    width: parent.width
                    spacing: 8 * rightFlick.host.unit
                    InlineToolPill {
                        objectName: "inlineIdentityBtn"
                        visible: rightFlick.host.view?.inspector?.packaged === true && rightFlick.host.view?.inspector?.isDisc !== true
                        label: rightFlick.host.view?.inspector?.identityButtonLabel ?? ""
                        actCode: 12
                    }
                    InlineToolPill {
                        objectName: "inlineVerifyBtn"
                        visible: rightFlick.host.view?.inspector?.packaged === true
                        label: rightFlick.host.view?.inspector?.verifyLabel ?? ""
                        actCode: 13
                    }
                    InlineToolPill {
                        objectName: "inlineMigrateBtn"
                        visible: rightFlick.host.view?.inspector?.packaged === true
                        label: rightFlick.host.view?.inspector?.migrateLabel ?? ""
                        actCode: 14
                    }
                    InlineToolPill {
                        objectName: "inlineOpenFolderBtn"
                        visible: rightFlick.host.view?.inspector?.hasFolder === true
                        label: rightFlick.host.view?.inspector?.openFolderLabel ?? ""
                        actCode: 15
                    }
                    Rectangle {
                        objectName: "plannedUnpackBadge"
                        height: 30 * rightFlick.host.unit
                        width: plnTxt.implicitWidth + 18 * rightFlick.host.unit
                        radius: 15 * rightFlick.host.unit
                        color: rightFlick.host.raisedColor
                        border.width: 1 * rightFlick.host.unit
                        border.color: rightFlick.host.hairlineColor
                        CardLine {
                            id: plnTxt
                            anchors.centerIn: parent
                            unit: rightFlick.host.unit
                            boardLine: true
                            size: 12
                            color: rightFlick.host.mutedColor
                            text: rightFlick.host.view?.plannedUnpackLabel ?? ""
                        }
                    }
                }

                Item {
                    width: parent.width
                    height: 30 * rightFlick.host.unit
                    CardLine {
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        unit: rightFlick.host.unit
                        boardLine: true
                        size: 13
                        weight: Font.DemiBold
                        spacing: 1.2
                        color: rightFlick.host.mutedColor
                        text: rightFlick.host.view?.inspector?.layersHeading ?? ""
                    }
                    Rectangle {
                        objectName: "inlineAttachPatchBtn"
                        visible: rightFlick.host.view?.inspector?.canAttachPatch === true
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        height: 28 * rightFlick.host.unit
                        width: attTxt.implicitWidth + 18 * rightFlick.host.unit
                        radius: 14 * rightFlick.host.unit
                        color: rightFlick.host.coronaColor
                        CardLine {
                            id: attTxt
                            anchors.centerIn: parent
                            unit: rightFlick.host.unit
                            boardLine: true
                            size: 12.5
                            weight: Font.DemiBold
                            color: rightFlick.host.groundColor
                            text: rightFlick.host.view?.inspector?.attachPatchLabel ?? ""
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: rightFlick.host.tool.eclipseActCode(16, "")
                        }
                    }
                    Rectangle {
                        objectName: "inlineDiscPlannedBadge"
                        visible: rightFlick.host.view?.inspector?.isDisc === true
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        height: 26 * rightFlick.host.unit
                        width: discPlnTxt.implicitWidth + 14 * rightFlick.host.unit
                        radius: 13 * rightFlick.host.unit
                        color: Qt.alpha(Kit.Tokens.attention, 0.2)
                        CardLine {
                            id: discPlnTxt
                            anchors.centerIn: parent
                            unit: rightFlick.host.unit
                            boardLine: true
                            size: 12
                            weight: Font.DemiBold
                            color: Kit.Tokens.attention
                            text: rightFlick.host.view?.inspector?.discPlannedLabel ?? ""
                        }
                    }
                }

                CardLine {
                    visible: rightFlick.host.view?.inspector?.isDisc === true
                    width: parent.width
                    unit: rightFlick.host.unit
                    boardLine: true
                    size: 13
                    color: rightFlick.host.mutedColor
                    wrapMode: Text.WordWrap
                    text: rightFlick.host.view?.inspector?.discPlannedNote ?? ""
                }

                CardLine {
                    visible: rightFlick.host.view?.inspector?.isDisc !== true && (rightFlick.host.view?.inspector?.inlineLayers?.length ?? 0) === 0
                    width: parent.width
                    unit: rightFlick.host.unit
                    boardLine: true
                    size: 13
                    color: rightFlick.host.dimColor
                    wrapMode: Text.WordWrap
                    text: rightFlick.host.view?.inspector?.emptyLayersNote ?? ""
                }

                Repeater {
                    model: rightFlick.host.view?.inspector?.inlineLayers ?? []
                    Rectangle {
                        id: lyCard
                        required property var modelData
                        objectName: lyCard.modelData.objectName ?? ""
                        width: parent.width
                        height: 66 * rightFlick.host.unit
                        radius: 12 * rightFlick.host.unit
                        color: rightFlick.host.groundColor
                        border.width: 1 * rightFlick.host.unit
                        border.color: rightFlick.host.hairlineColor

                        Column {
                            anchors.fill: parent
                            anchors.margins: 10 * rightFlick.host.unit
                            spacing: 4 * rightFlick.host.unit
                            Item {
                                width: parent.width
                                height: 22 * rightFlick.host.unit
                                CardLine {
                                    anchors.left: parent.left
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: parent.width - 130 * rightFlick.host.unit
                                    unit: rightFlick.host.unit
                                    boardLine: true
                                    size: 14
                                    weight: Font.DemiBold
                                    color: rightFlick.host.inkColor
                                    elide: Text.ElideRight
                                    text: lyCard.modelData.titleLine ?? ""
                                }
                                Row {
                                    anchors.right: parent.right
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 6 * rightFlick.host.unit
                                    CardLine {
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: rightFlick.host.unit
                                        boardLine: true
                                        size: 11.5
                                        weight: Font.Bold
                                        family: Kit.Tokens.faceCode
                                        color: rightFlick.host.coronaColor
                                        text: lyCard.modelData.format ?? ""
                                    }
                                    CardLine {
                                        anchors.verticalCenter: parent.verticalCenter
                                        unit: rightFlick.host.unit
                                        boardLine: true
                                        size: 11.5
                                        weight: Font.DemiBold
                                        color: lyCard.modelData.crcMatch === true ? Kit.Tokens.success : Kit.Tokens.attention
                                        text: lyCard.modelData.crcLabel ?? ""
                                    }
                                }
                            }
                            Item {
                                width: parent.width
                                height: 22 * rightFlick.host.unit
                                CardLine {
                                    anchors.left: parent.left
                                    anchors.verticalCenter: parent.verticalCenter
                                    unit: rightFlick.host.unit
                                    boardLine: true
                                    size: 11.5
                                    color: rightFlick.host.dimColor
                                    text: lyCard.modelData.plannedNote ?? ""
                                }
                                Row {
                                    anchors.right: parent.right
                                    anchors.verticalCenter: parent.verticalCenter
                                    spacing: 6 * rightFlick.host.unit
                                    Rectangle {
                                        visible: lyCard.modelData.canUp === true
                                        width: 24 * rightFlick.host.unit
                                        height: 22 * rightFlick.host.unit
                                        radius: 6 * rightFlick.host.unit
                                        color: rightFlick.host.raisedColor
                                        CardLine { anchors.centerIn: parent; unit: rightFlick.host.unit; boardLine: true; size: 12; color: rightFlick.host.inkColor; text: lyCard.modelData.upGlyph ?? "" }
                                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: rightFlick.host.tool.eclipseActCode(17, lyCard.modelData.indexKey ?? "") }
                                    }
                                    Rectangle {
                                        visible: lyCard.modelData.canDown === true
                                        width: 24 * rightFlick.host.unit
                                        height: 22 * rightFlick.host.unit
                                        radius: 6 * rightFlick.host.unit
                                        color: rightFlick.host.raisedColor
                                        CardLine { anchors.centerIn: parent; unit: rightFlick.host.unit; boardLine: true; size: 12; color: rightFlick.host.inkColor; text: lyCard.modelData.downGlyph ?? "" }
                                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: rightFlick.host.tool.eclipseActCode(18, lyCard.modelData.indexKey ?? "") }
                                    }
                                    Rectangle {
                                        width: 24 * rightFlick.host.unit
                                        height: 22 * rightFlick.host.unit
                                        radius: 6 * rightFlick.host.unit
                                        color: Qt.alpha(Kit.Tokens.error, 0.22)
                                        CardLine { anchors.centerIn: parent; unit: rightFlick.host.unit; boardLine: true; size: 12; color: rightFlick.host.roseColor; text: lyCard.modelData.rmGlyph ?? "" }
                                        MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: rightFlick.host.tool.eclipseActCode(19, lyCard.modelData.indexKey ?? "") }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        Rectangle {
            id: actionsCard
            objectName: "actionsCard"
            width: parent.width
            height: actionsCol.height + 44 * rightFlick.host.unit
            radius: 22 * rightFlick.host.unit
            color: rightFlick.host.surfaceColor
            border.width: 1 * rightFlick.host.unit
            border.color: rightFlick.host.hairlineColor

            Column {
                id: actionsCol
                x: 26 * rightFlick.host.unit
                y: 22 * rightFlick.host.unit
                width: 584 * rightFlick.host.unit
                spacing: 14 * rightFlick.host.unit

                Item {
                    width: parent.width
                    height: 24 * rightFlick.host.unit
                    CardLine {
                        objectName: "actionsTitle"
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        unit: rightFlick.host.unit
                        boardLine: true
                        size: 18
                        weight: Font.DemiBold
                        color: rightFlick.host.inkColor
                        text: rightFlick.host.view?.actionsTitle ?? ""
                    }
                    CardLine {
                        objectName: "actionsHint"
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        unit: rightFlick.host.unit
                        boardLine: true
                        size: 14
                        weight: Font.Normal
                        color: rightFlick.host.dimColor
                        text: rightFlick.host.view?.actionsHint ?? ""
                    }
                }

                Grid {
                    columns: 2
                    columnSpacing: 10 * rightFlick.host.unit
                    rowSpacing: 10 * rightFlick.host.unit
                    width: parent.width

                    Repeater {
                        model: rightFlick.host.view?.inspector?.tiles
                        Item {
                            id: tileItem
                            required property int index
                            required property var modelData
                            readonly property bool queued: tileItem.modelData.queued === true
                            readonly property bool enabledTile: tileItem.modelData.enabled !== false

                            objectName: "actionTile." + tileItem.modelData.key
                            width: 287 * rightFlick.host.unit
                            height: 68 * rightFlick.host.unit
                            opacity: tileItem.enabledTile ? 1.0 : 0.48

                            Kit.FocusRing {
                                anchors.fill: parent
                                visible: tileItem.modelData.focused === true
                                radius: 15 * rightFlick.host.unit
                                gap: 3 * rightFlick.host.unit
                                thickness: 2.5 * rightFlick.host.unit
                                bandRadius: 20.5 * rightFlick.host.unit
                                glowColor: Qt.alpha(Kit.Tokens.glowColor, 0.42)
                                glowBlur: 32 * rightFlick.host.unit
                                glowSpread: 6 * rightFlick.host.unit
                                pixelScale: rightFlick.host.pixelScale
                            }

                            Rectangle {
                                anchors.fill: parent
                                radius: 15 * rightFlick.host.unit
                                color: tileItem.queued ? Qt.alpha(rightFlick.host.roseColor, 0.09) : rightFlick.host.groundColor
                                border.width: tileItem.queued ? 1.5 * rightFlick.host.unit : 1 * rightFlick.host.unit
                                border.color: tileItem.queued ? rightFlick.host.roseColor : rightFlick.host.hairlineColor

                                Column {
                                    x: 16 * rightFlick.host.unit
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: parent.width - 32 * rightFlick.host.unit
                                    spacing: 3 * rightFlick.host.unit

                                    Item {
                                        width: parent.width
                                        height: 20 * rightFlick.host.unit
                                        CardLine {
                                            anchors.left: parent.left
                                            anchors.verticalCenter: parent.verticalCenter
                                            width: parent.width - (tileItem.queued ? 68 * rightFlick.host.unit : 0)
                                            elide: Text.ElideRight
                                            unit: rightFlick.host.unit
                                            boardLine: true
                                            size: 16
                                            weight: Font.DemiBold
                                            color: rightFlick.host.inkColor
                                            text: tileItem.modelData.title ?? ""
                                        }
                                        CardLine {
                                            visible: tileItem.queued
                                            anchors.right: parent.right
                                            anchors.verticalCenter: parent.verticalCenter
                                            unit: rightFlick.host.unit
                                            boardLine: true
                                            size: 11.5
                                            weight: Font.Bold
                                            family: Kit.Tokens.faceCode
                                            color: rightFlick.host.roseColor
                                            text: tileItem.modelData.queuedTag ?? ""
                                        }
                                    }

                                    CardLine {
                                        width: parent.width
                                        elide: Text.ElideRight
                                        unit: rightFlick.host.unit
                                        boardLine: true
                                        size: 13
                                        weight: Font.Normal
                                        color: rightFlick.host.mutedColor
                                        text: tileItem.modelData.sub ?? ""
                                    }
                                }

                                MouseArea {
                                    anchors.fill: parent
                                    enabled: tileItem.enabledTile
                                    cursorShape: tileItem.enabledTile ? Qt.PointingHandCursor : Qt.ArrowCursor
                                    onClicked: rightFlick.host.tool.eclipseActCode(5, tileItem.modelData.key)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    }
}
