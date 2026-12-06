pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.App

// ToolTable filter pill bar and virtualized data rows table.
Item {
    id: rowsPane
    required property var host
    required property var rowsModel

    readonly property int focusedIndex: rowsPane.host.focusedIndex
    readonly property int focusedFilterIndex: rowsPane.host.focusedFilterIndex

    onFocusedIndexChanged: {
        if (rowsPane.focusedIndex >= 0 && rowsPane.focusedIndex < rowsPane.rowsModel.count)
            tableFlick.positionViewAtIndex(rowsPane.focusedIndex, ListView.Contain)
    }

    onFocusedFilterIndexChanged: {
        if (rowsPane.focusedFilterIndex < 0 || rowsPane.focusedFilterIndex >= filterRep.count) return
        const pill = filterRep.itemAt(rowsPane.focusedFilterIndex)
        if (!pill) return
        const left = pill.x
        const right = left + pill.width
        if (left < filterFlick.contentX) filterFlick.contentX = left
        else if (right > filterFlick.contentX + filterFlick.width) filterFlick.contentX = right - filterFlick.width
    }

    Flickable {
        id: filterFlick
        objectName: "toolFilters"
        x: 96 * rowsPane.host.unit
        y: 276 * rowsPane.host.unit + rowsPane.host.topOffset
        width: 1160 * rowsPane.host.unit
        height: 44 * rowsPane.host.unit
        contentWidth: filterRow.implicitWidth
        contentHeight: height
        clip: contentWidth > width
        Row {
            id: filterRow
            spacing: 10 * rowsPane.host.unit
            Repeater {
                id: filterRep
                model: rowsPane.host.view?.filters ?? null
                Item {
                    id: pill
                    required property int index
                    required property var modelData
                    readonly property bool hasCount: (pill.modelData.countText ?? "").length > 0
                    readonly property int liveCount: pill.modelData.liveCount ?? 0
                    objectName: pill.modelData.objectName ?? ""
                    height: 44 * rowsPane.host.unit
                    width: pillRow.implicitWidth + (pill.hasCount ? 34 : 40) * rowsPane.host.unit
                    readonly property bool focused: rowsPane.host.focusedZone === 0 && rowsPane.host.focusedFilterIndex === pill.index
                    Kit.FocusRing {
                        visible: pill.focused
                        anchors.fill: pillBox
                        radius: 22 * rowsPane.host.unit
                        gap: 4 * rowsPane.host.unit
                        thickness: 3 * rowsPane.host.unit
                        bandRadius: 29 * rowsPane.host.unit
                        glowColor: ThemeInk.glowStrong
                        glowBlur: 40 * rowsPane.host.unit
                        glowSpread: 10 * rowsPane.host.unit
                        pixelScale: rowsPane.host.pixelScale
                    }
                    Rectangle {
                        id: pillBox
                        anchors.fill: parent
                        radius: 22 * rowsPane.host.unit
                        color: pill.modelData.active ? Kit.Tokens.accent : "transparent"
                        border.width: pill.modelData.active ? 0 : (pill.hasCount ? 1.5 : 2) * rowsPane.host.unit
                        border.color: ThemeInk.pillBorder
                    }
                    Row {
                        id: pillRow
                        x: (pill.hasCount ? 17 : 20) * rowsPane.host.unit
                        y: (pill.height - pillRow.height) / 2
                        spacing: 8 * rowsPane.host.unit
                        CardLine {
                            id: pillLabel
                            objectName: pill.modelData.labelObjectName ?? ""
                            y: (pillRow.height - height) / 2
                            unit: rowsPane.host.unit
                            boardLine: true
                            boardLineHeight: pill.hasCount ? 22 : 0
                            text: pill.modelData.label ?? ""
                            size: pill.hasCount ? 17 : 20
                            weight: pill.modelData.active ? Font.DemiBold : Font.Normal
                            color: pill.modelData.active ? Kit.Tokens.overAccent : ThemeInk.body
                        }
                        CardLine {
                            objectName: pill.modelData.countObjectName ?? ""
                            visible: pill.hasCount
                            y: (pillRow.height - height) / 2
                            unit: rowsPane.host.unit
                            boardLine: true
                            boardLineHeight: 18
                            text: pill.modelData.countText ?? ""
                            size: 14
                            weight: Font.Normal
                            family: Kit.Tokens.faceCode
                            color: pill.modelData.active ? ThemeInk.overAccentMuted : ThemeInk.dim
                        }
                        Rectangle {
                            objectName: "filterLiveBadge." + (pill.modelData.key ?? "")
                            visible: pill.liveCount > 0
                            y: (pillRow.height - height) / 2
                            width: 8 * rowsPane.host.unit
                            height: 8 * rowsPane.host.unit
                            radius: 4 * rowsPane.host.unit
                            color: pill.modelData.active ? Kit.Tokens.overAccent : Kit.Tokens.coronaColor
                        }
                    }
                    MouseArea {
                        anchors.fill: parent
                        onClicked: rowsPane.host.tool.eclipseChooseFilter(pill.modelData.key ?? "")
                    }
                }
            }
        }
    }

    Item {
        id: tableBlock
        objectName: "toolTable"
        x: 96 * rowsPane.host.unit
        y: 340 * rowsPane.host.unit + rowsPane.host.topOffset
        width: 1160 * rowsPane.host.unit
        height: Math.max(200 * rowsPane.host.unit, 672 * rowsPane.host.unit - rowsPane.host.topOffset)
        Item {
            objectName: "tableHeader"
            x: 0
            y: 0
            width: tableBlock.width
            height: 40 * rowsPane.host.unit
            Row {
                x: 20 * rowsPane.host.unit
                height: parent.height
                spacing: 16 * rowsPane.host.unit
                Repeater {
                    model: rowsPane.host.colSpecs
                    Item {
                        id: hdrCol
                        required property var modelData
                        width: (hdrCol.modelData.width ?? 100) * rowsPane.host.unit
                        height: parent.height
                        CardLine {
                            objectName: hdrCol.modelData.objectName ?? ""
                            visible: (hdrCol.modelData.title ?? "").length > 0
                            y: (parent.height - height) / 2
                            width: parent.width
                            unit: rowsPane.host.unit
                            boardLine: true
                            text: hdrCol.modelData.title ?? ""
                            size: 16
                            weight: Font.Normal
                            spacing: 2.24
                            capitalization: Font.AllUppercase
                            color: ThemeInk.dim
                        }
                    }
                }
            }
        }
        ListView {
            id: tableFlick
            x: 0
            y: 48 * rowsPane.host.unit
            width: tableBlock.width
            height: tableBlock.height - 48 * rowsPane.host.unit
            spacing: 8 * rowsPane.host.unit
            reuseItems: true
            clip: contentHeight > height
            boundsBehavior: Flickable.StopAtBounds
            readonly property int targetFocusIndex: rowsPane.host.focusedIndex >= 0 && rowsPane.host.focusedIndex < rowsPane.rowsModel.count ? rowsPane.host.focusedIndex : -1
            model: rowsPane.rowsModel
            Binding {
                target: tableFlick
                property: "currentIndex"
                value: tableFlick.targetFocusIndex
            }
            onCountChanged: {
                if (tableFlick.currentIndex !== tableFlick.targetFocusIndex) tableFlick.currentIndex = tableFlick.targetFocusIndex
                if (tableFlick.targetFocusIndex >= 0) tableFlick.positionViewAtIndex(tableFlick.targetFocusIndex, ListView.Contain)
            }
            onCurrentIndexChanged: {
                if (tableFlick.currentIndex !== tableFlick.targetFocusIndex) tableFlick.currentIndex = tableFlick.targetFocusIndex
                if (tableFlick.currentIndex >= 0) tableFlick.positionViewAtIndex(tableFlick.currentIndex, ListView.Contain)
            }
            delegate: Item {
                id: rowItem
                required property int index
                required property var model
                readonly property var itemData: rowItem.model.item
                readonly property bool rowFocused: rowsPane.host.focusedZone === 1 && rowItem.index === rowsPane.host.focusedIndex
                readonly property var cellNames: rowItem.itemData.cellObjectNames ?? null
                objectName: rowItem.itemData.objectName ?? ""
                width: tableFlick.width
                height: Math.max(66 * rowsPane.host.unit, cellsRow.implicitHeight + 20 * rowsPane.host.unit)
                Kit.FocusRing {
                    objectName: rowItem.itemData.ringObjectName ?? ""
                    visible: rowItem.rowFocused
                    anchors.fill: rowBg
                    radius: 16 * rowsPane.host.unit
                    gap: 4 * rowsPane.host.unit
                    thickness: 3 * rowsPane.host.unit
                    bandRadius: 23 * rowsPane.host.unit
                    glowColor: ThemeInk.glowStrong
                    glowBlur: 40 * rowsPane.host.unit
                    glowSpread: 10 * rowsPane.host.unit
                    pixelScale: rowsPane.host.pixelScale
                }
                Rectangle {
                    id: rowBg
                    objectName: rowItem.itemData.bgObjectName ?? ""
                    anchors.fill: parent
                    radius: 16 * rowsPane.host.unit
                    color: rowItem.rowFocused ? Kit.Tokens.surfaceRaised : Kit.Tokens.inputSurface
                    border.width: rowItem.rowFocused ? 0 : (rowItem.itemData.scraping === true ? 1.5 : 1) * rowsPane.host.unit
                    border.color: rowItem.itemData.scraping === true ? Kit.Tokens.coronaColor : ThemeInk.hairline
                }
                Row {
                    id: cellsRow
                    x: 20 * rowsPane.host.unit
                    y: (parent.height - height) / 2
                    spacing: 16 * rowsPane.host.unit
                    Repeater {
                        model: rowItem.itemData.cells ?? null
                        Item {
                            id: cellWrap
                            required property int index
                            required property string modelData
                            readonly property real colW: (rowsPane.host.colSpecs && rowsPane.host.colSpecs[cellWrap.index] ? (rowsPane.host.colSpecs[cellWrap.index].width ?? 100) : 100) * rowsPane.host.unit
                            readonly property bool isMono: rowsPane.host.isLibrary && (rowItem.itemData.cellMono ? rowItem.itemData.cellMono[cellWrap.index] === true : false)
                            readonly property string subLine: rowsPane.host.isLibrary && rowItem.itemData.cellSubs ? (rowItem.itemData.cellSubs[cellWrap.index] ?? "") : ""
                            readonly property var chipData: rowItem.itemData.statusChip ?? null
                            readonly property bool hasChip: rowsPane.host.isLibrary && cellWrap.index === 5 && ((cellWrap.chipData?.text ?? "").length > 0)
                            width: cellWrap.colW
                            height: cellWrap.hasChip ? 26 * rowsPane.host.unit : cellCol.height
                            y: (cellsRow.height - height) / 2
                            Column {
                                id: cellCol
                                visible: !cellWrap.hasChip
                                width: parent.width
                                spacing: 2 * rowsPane.host.unit
                                CardLine {
                                    id: cellText
                                    objectName: rowItem.cellNames ? (rowItem.cellNames[cellWrap.index] ?? "") : ""
                                    width: parent.width
                                    unit: rowsPane.host.unit
                                    boardLine: true
                                    boardLineHeight: rowsPane.host.isLibrary ? 22 : 26
                                    lineHeight: rowsPane.host.isLibrary ? 22 : 26
                                    lineHeightMode: Text.FixedHeight
                                    wrapMode: cellWrap.isMono ? Text.NoWrap : Text.WordWrap
                                    elide: cellWrap.isMono ? Text.ElideRight : Text.ElideNone
                                    text: cellWrap.modelData
                                    size: rowsPane.host.isLibrary ? (cellWrap.isMono ? 16 : 17) : 20
                                    weight: rowsPane.host.isLibrary && cellWrap.isMono && cellWrap.index === 0 ? Font.DemiBold : Font.Normal
                                    family: cellWrap.isMono ? Kit.Tokens.faceCode : Kit.Tokens.faceText
                                    color: rowsPane.host.isLibrary && cellWrap.index === 3 ? Kit.Tokens.accent : (rowsPane.host.isLibrary && cellWrap.index === 1 ? Kit.Tokens.muted : Kit.Tokens.textStrong)
                                    horizontalAlignment: rowsPane.host.isLibrary && cellWrap.index === 4 ? Text.AlignRight : Text.AlignLeft
                                }
                                CardLine {
                                    visible: cellWrap.subLine.length > 0
                                    width: parent.width
                                    unit: rowsPane.host.unit
                                    boardLine: true
                                    text: cellWrap.subLine
                                    size: 14
                                    weight: Font.Normal
                                    color: Kit.Tokens.muted
                                    elide: Text.ElideRight
                                }
                            }
                            Rectangle {
                                visible: cellWrap.hasChip
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                height: 26 * rowsPane.host.unit
                                width: chipLine.width + 20 * rowsPane.host.unit
                                radius: 13 * rowsPane.host.unit
                                readonly property int toneCode: cellWrap.chipData?.toneCode ?? 0
                                color: toneCode === 1 ? ThemeInk.errorFill : (toneCode === 2 ? ThemeInk.attentionFill : Kit.Tokens.surface)
                                border.width: 1 * rowsPane.host.unit
                                border.color: toneCode === 1 ? ThemeInk.rose : (toneCode === 2 ? ThemeInk.accentSoft : ThemeInk.pillBorder)
                                CardLine {
                                    id: chipLine
                                    objectName: "tableChip." + rowItem.index
                                    anchors.centerIn: parent
                                    unit: rowsPane.host.unit
                                    boardLine: true
                                    text: cellWrap.chipData?.text ?? ""
                                    size: 13
                                    weight: Font.DemiBold
                                    color: (cellWrap.chipData?.toneCode ?? 0) === 1 ? ThemeInk.rose : ((cellWrap.chipData?.toneCode ?? 0) === 2 ? Kit.Tokens.accent : Kit.Tokens.muted)
                                }
                            }
                        }
                    }
                }
                MouseArea {
                    anchors.fill: parent
                    onClicked: rowsPane.host.tool.eclipseActCode(3, rowItem.itemData.key ?? "")
                    onDoubleClicked: rowsPane.host.tool.eclipseNav(4)
                }
                Rectangle {
                    objectName: "rowActionBtn." + rowItem.index
                    visible: (rowItem.itemData.rowActionLabel ?? "").length > 0
                    anchors.right: parent.right
                    anchors.rightMargin: 12 * rowsPane.host.unit
                    anchors.verticalCenter: parent.verticalCenter
                    height: 30 * rowsPane.host.unit
                    width: rActTxt.implicitWidth + 20 * rowsPane.host.unit
                    radius: 15 * rowsPane.host.unit
                    color: Kit.Tokens.surfaceRaised
                    border.width: 1 * rowsPane.host.unit
                    border.color: ThemeInk.pillBorder
                    CardLine {
                        id: rActTxt
                        anchors.centerIn: parent
                        unit: rowsPane.host.unit
                        boardLine: true
                        text: rowItem.itemData.rowActionLabel ?? ""
                        size: 13
                        weight: Font.DemiBold
                        color: Kit.Tokens.textStrong
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: rowsPane.host.tool.eclipseActCode(rowItem.itemData.rowActionCode ?? 0, rowItem.itemData.key ?? "")
                    }
                }
            }
            CardLine {
                objectName: "tableEmpty"
                visible: rowsPane.rowsModel.count === 0
                width: tableFlick.width
                unit: rowsPane.host.unit
                boardLine: true
                boardLineHeight: 29
                text: rowsPane.host.view?.emptyMessage ?? ""
                size: 20
                weight: Font.Normal
                color: Kit.Tokens.muted
            }
        }
    }
}
