pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.App

// Middle Shaders column: source switch, folder filters, search, category strip, and preset list.
Item {
    id: catalog
    required property var host
    required property var catsModel
    required property var presetsModel

    // Unified 5 source pills (All | Recent | EmuSen's | libretro | Favorites) (x 504, y 130, w 462, h 46).
    Rectangle {
        id: sourceSwitch
        objectName: "sourceSwitch"
        x: 504 * catalog.host.px
        y: 130 * catalog.host.px
        width: 462 * catalog.host.px
        height: 46 * catalog.host.px
        radius: 23 * catalog.host.px
        color: Kit.Tokens.inputSurface
        border.width: 1 * catalog.host.px
        border.color: ThemeInk.hairline
        Kit.EdgeFade {
            anchors.fill: parent
            anchors.margins: 5 * catalog.host.px
            length: 28 * catalog.host.px
            pixelScale: catalog.host.pixelScale
            fadeLeft: sourceStrip.contentX > 1
            fadeRight: sourceStrip.contentX < sourceStrip.contentWidth - sourceStrip.width - 1
            Flickable {
                id: sourceStrip
                anchors.fill: parent
                // The row follows its chosen pill, kept in the middle where the row is longer than its place.
                property real shownX: 0
                contentX: Math.max(0, Math.min(Math.max(0, sourceStrip.contentWidth - sourceStrip.width), sourceStrip.shownX - sourceStrip.width / 2))
                Behavior on contentX {
                    enabled: !Kit.Tokens.reducedMotion
                    NumberAnimation { duration: 120; easing.type: Easing.OutCubic }
                }
                contentWidth: sourceRow.width
                contentHeight: height
                clip: contentWidth > width
                boundsBehavior: Flickable.StopAtBounds
                Row {
                    id: sourceRow
                    spacing: 5 * catalog.host.px
                    Repeater {
                        model: catalog.host.model?.allSources ?? []
                        Rectangle {
                            id: srcTab
                            required property var modelData
                            readonly property int srcIdx: srcTab.modelData.index ?? -1
                            readonly property bool isActive: catalog.host.settings.shadersSourceIdx === srcTab.srcIdx
                            readonly property bool isFocused: catalog.host.settings.shadersFocusZone === 0 && catalog.host.settings.shadersSourceIdx === srcTab.srcIdx
                            objectName: srcTab.modelData.pillName ?? ""
                            Binding {
                                target: sourceStrip
                                property: "shownX"
                                value: srcTab.x + srcTab.width / 2
                                when: srcTab.isActive
                                restoreMode: Binding.RestoreNone
                            }
                            width: srcWords.width + 16 * catalog.host.px
                            height: 36 * catalog.host.px
                            radius: 18 * catalog.host.px
                            color: srcTab.isActive ? Kit.Tokens.accent : "transparent"
                            Kit.FocusRing {
                                objectName: srcTab.modelData.ringName ?? ""
                                visible: srcTab.isFocused
                                anchors.fill: parent
                                radius: 18 * catalog.host.px
                                gap: 2 * catalog.host.px
                                thickness: 2.5 * catalog.host.px
                                bandRadius: 22 * catalog.host.px
                                glowColor: Kit.Tokens.glowColor
                                glowBlur: 24 * catalog.host.px
                                glowSpread: 5 * catalog.host.px
                                pixelScale: catalog.host.pixelScale
                            }
                            CardLine {
                                id: srcWords
                                objectName: srcTab.modelData.textName ?? ""
                                x: (srcTab.width - srcWords.width) / 2
                                y: (srcTab.height - srcWords.height) / 2
                                unit: catalog.host.px
                                boardLine: true
                                size: 12
                                weight: srcTab.isActive ? Font.DemiBold : Font.Normal
                                color: srcTab.isActive ? Kit.Tokens.overAccent : ThemeInk.body
                                text: srcTab.modelData.text ?? ""
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: catalog.host.settings.shadersSource(srcTab.srcIdx)
                            }
                        }
                    }
                }
            }
        }
    }

    // Folders filter row directly below the 5 source pills (x 504, y 184, w 462, h 34).
    Kit.EdgeFade {
        x: 504 * catalog.host.px
        y: 184 * catalog.host.px
        width: 462 * catalog.host.px
        height: 34 * catalog.host.px
        length: 28 * catalog.host.px
        pixelScale: catalog.host.pixelScale
        fadeLeft: folderStrip.contentX > 1
        fadeRight: folderStrip.contentX < folderStrip.contentWidth - folderStrip.width - 1
        Flickable {
            id: folderStrip
            objectName: "shaderFolderStrip"
            anchors.fill: parent
            property real shownX: 0
            contentX: Math.max(0, Math.min(Math.max(0, folderStrip.contentWidth - folderStrip.width), folderStrip.shownX - folderStrip.width / 2))
            Behavior on contentX {
                enabled: !Kit.Tokens.reducedMotion
                NumberAnimation { duration: 120; easing.type: Easing.OutCubic }
            }
            contentWidth: folderRowWrap.width
            contentHeight: height
            clip: contentWidth > width
            boundsBehavior: Flickable.StopAtBounds
            Row {
                id: folderRowWrap
                spacing: 6 * catalog.host.px
                CardLine {
                    objectName: "shaderFoldersLabel"
                    anchors.verticalCenter: parent.verticalCenter
                    unit: catalog.host.px
                    boardLine: true
                    size: 13
                    weight: Font.Medium
                    color: Kit.Tokens.muted
                    text: catalog.host.labels?.foldersPrefix ?? ""
                }
                Repeater {
                    model: catalog.host.model?.folders ?? []
                    Rectangle {
                        id: fldPill
                        required property var modelData
                        readonly property bool isActive: fldPill.modelData.active === true
                        readonly property bool isFocused: catalog.host.settings.shadersFocusZone === 12 && fldPill.isActive
                        objectName: fldPill.modelData.pillName ?? ""
                        Binding {
                            target: folderStrip
                            property: "shownX"
                            value: fldPill.x + fldPill.width / 2
                            when: fldPill.isActive
                            restoreMode: Binding.RestoreNone
                        }
                        Kit.FocusRing {
                            objectName: fldPill.modelData.ringName ?? ""
                            visible: fldPill.isFocused
                            anchors.fill: parent
                            radius: 15 * catalog.host.px
                            gap: 2 * catalog.host.px
                            thickness: 2 * catalog.host.px
                            glowColor: Kit.Tokens.glowColor
                            glowBlur: 24 * catalog.host.px
                            glowSpread: 4 * catalog.host.px
                            pixelScale: catalog.host.pixelScale
                        }
                        width: fldTxt.width + 18 * catalog.host.px
                        height: 30 * catalog.host.px
                        radius: 15 * catalog.host.px
                        color: fldPill.isActive ? Kit.Tokens.accent : Kit.Tokens.inputSurface
                        border.width: fldPill.isActive ? 0 : 1 * catalog.host.px
                        border.color: ThemeInk.hairline
                        CardLine {
                            id: fldTxt
                            anchors.centerIn: parent
                            unit: catalog.host.px
                            boardLine: true
                            size: 12
                            family: Kit.Tokens.faceCode
                            weight: fldPill.isActive ? Font.Bold : Font.Normal
                            color: fldPill.isActive ? Kit.Tokens.overAccent : ThemeInk.body
                            text: fldPill.modelData.label ?? ""
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: catalog.host.settings.shadersCategory(fldPill.modelData.code ?? 200)
                        }
                    }
                }
            }
        }
    }

    // Search pill (x 504, y 226, w 462, h 44).
    Rectangle {
        id: searchPill
        objectName: "searchBar"
        x: 504 * catalog.host.px
        y: 226 * catalog.host.px
        width: 462 * catalog.host.px
        height: 44 * catalog.host.px
        radius: 22 * catalog.host.px
        color: Kit.Tokens.inputSurface
        border.width: 1 * catalog.host.px
        border.color: ThemeInk.hairline
        readonly property bool isFocused: catalog.host.settings.shadersFocusZone === 3
        Kit.FocusRing {
            objectName: "searchRing"
            visible: searchPill.isFocused
            anchors.fill: parent
            radius: 22 * catalog.host.px
            gap: 3 * catalog.host.px
            thickness: 3 * catalog.host.px
            bandRadius: 28 * catalog.host.px
            glowColor: Kit.Tokens.glowColor
            glowBlur: 34 * catalog.host.px
            glowSpread: 8 * catalog.host.px
            pixelScale: catalog.host.pixelScale
        }
        Shape {
            id: searchIcon
            x: 16 * catalog.host.px
            y: 12 * catalog.host.px
            readonly property real box: 24
            width: searchIcon.box
            height: searchIcon.box
            scale: (20 * catalog.host.px) / searchIcon.box
            transformOrigin: Item.TopLeft
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                fillColor: "transparent"
                strokeColor: Kit.Tokens.muted
                strokeWidth: 2
                capStyle: ShapePath.RoundCap
                PathAngleArc { centerX: 11; centerY: 11; radiusX: 7; radiusY: 7; startAngle: 0; sweepAngle: 360 }
                PathMove { x: 16.5; y: 16.5 }
                PathLine { x: 21; y: 21 }
            }
        }
        CardLine {
            id: searchWord
            objectName: "searchText"
            x: 46 * catalog.host.px
            y: (searchPill.height - searchWord.height) / 2
            width: searchPill.width - 66 * catalog.host.px
            unit: catalog.host.px
            boardLine: true
            size: 16
            weight: Font.Normal
            color: (catalog.host.search?.hasText === true) ? Kit.Tokens.text : Kit.Tokens.muted
            elide: Text.ElideRight
            text: (catalog.host.search?.hasText === true) ? (catalog.host.search?.text ?? "") : (catalog.host.search?.placeholder ?? "")
        }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: catalog.host.settings.shadersSearch()
        }
    }

    // Category filter strip (x 504, y 278, w 462, h 38).
    Kit.EdgeFade {
        x: 504 * catalog.host.px
        y: 278 * catalog.host.px
        width: 462 * catalog.host.px
        height: 38 * catalog.host.px
        length: 28 * catalog.host.px
        pixelScale: catalog.host.pixelScale
        fadeLeft: categoryStrip.contentX > 1
        fadeRight: categoryStrip.contentX < categoryStrip.contentWidth - categoryStrip.width - 1
        Flickable {
            id: categoryStrip
            objectName: "categoryList"
            anchors.fill: parent
            property real shownX: 0
            contentX: Math.max(0, Math.min(Math.max(0, categoryStrip.contentWidth - categoryStrip.width), categoryStrip.shownX - categoryStrip.width / 2))
            Behavior on contentX {
                enabled: !Kit.Tokens.reducedMotion
                NumberAnimation { duration: 120; easing.type: Easing.OutCubic }
            }
            contentWidth: catRowWrap.width
            contentHeight: height
            clip: contentWidth > width
            boundsBehavior: Flickable.StopAtBounds
            Row {
                id: catRowWrap
                spacing: 8 * catalog.host.px
                Repeater {
                    model: catalog.catsModel
                    Rectangle {
                        id: catRow
                        required property int index
                        required property var model
                        readonly property var itemData: catRow.model.item
                        readonly property bool isActive: catRow.itemData.active === true
                        readonly property bool isFocused: catalog.host.settings.shadersFocusZone === 8 && catalog.host.settings.shadersCategoryIdx === catRow.index
                        objectName: catRow.itemData.rowName ?? ""
                        Binding {
                            target: categoryStrip
                            property: "shownX"
                            value: catRow.x + catRow.width / 2
                            when: catalog.host.settings.shadersCategoryIdx === catRow.index
                            restoreMode: Binding.RestoreNone
                        }
                        width: catName.width + catCount.width + 36 * catalog.host.px
                        height: 36 * catalog.host.px
                        radius: 18 * catalog.host.px
                        color: catRow.isActive ? Kit.Tokens.accent : (catRow.isFocused ? Kit.Tokens.surfaceRaised : Kit.Tokens.inputSurface)
                        border.width: catRow.isActive ? 0 : 1 * catalog.host.px
                        border.color: ThemeInk.hairline
                        Kit.FocusRing {
                            objectName: catRow.itemData.ringName ?? ""
                            visible: catRow.isFocused
                            anchors.fill: parent
                            radius: 18 * catalog.host.px
                            gap: 2 * catalog.host.px
                            thickness: 2 * catalog.host.px
                            glowColor: Kit.Tokens.glowColor
                            glowBlur: 24 * catalog.host.px
                            glowSpread: 4 * catalog.host.px
                            pixelScale: catalog.host.pixelScale
                        }
                        CardLine {
                            id: catName
                            objectName: catRow.itemData.nameName ?? ""
                            x: 14 * catalog.host.px
                            y: (catRow.height - catName.height) / 2
                            unit: catalog.host.px
                            boardLine: true
                            size: 15
                            weight: catRow.isActive ? Font.DemiBold : Font.Normal
                            color: catRow.isActive ? Kit.Tokens.overAccent : ThemeInk.body
                            text: catRow.itemData.name ?? ""
                        }
                        CardLine {
                            id: catCount
                            objectName: catRow.itemData.countName ?? ""
                            x: catName.x + catName.width + 8 * catalog.host.px
                            y: (catRow.height - catCount.height) / 2
                            unit: catalog.host.px
                            boardLine: true
                            size: 13
                            weight: Font.Normal
                            family: Kit.Tokens.faceCode
                            color: catRow.isActive ? Kit.Tokens.overAccent : Kit.Tokens.muted
                            text: catRow.itemData.count ?? ""
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: catalog.host.settings.shadersCategory(catRow.itemData.index ?? catRow.index)
                        }
                    }
                }
            }
        }
    }

    // Preset list (x 504, y 324, w 462, row h 88, gap 8) with EdgeFade clear of the footer hints.
    Kit.EdgeFade {
        x: 504 * catalog.host.px - catalog.host.reach
        y: 324 * catalog.host.px - catalog.host.reach
        width: 462 * catalog.host.px + 2 * catalog.host.reach
        height: 764 * catalog.host.px + 2 * catalog.host.reach
        length: catalog.host.reach
        pixelScale: catalog.host.pixelScale
        fadeTop: !presetFlick.atYBeginning
        fadeBottom: !presetFlick.atYEnd
        ListView {
            id: presetFlick
            objectName: "presetList"
            anchors.fill: parent
            topMargin: catalog.host.reach
            bottomMargin: catalog.host.reach
            spacing: 8 * catalog.host.px
            clip: true
            reuseItems: true
            boundsBehavior: Flickable.StopAtBounds
            interactive: presetFlick.contentHeight + 2 * catalog.host.reach > presetFlick.height
            model: catalog.presetsModel
            contentY: Math.max(0, Math.min(Math.max(0, presetFlick.contentHeight + 2 * catalog.host.reach - presetFlick.height), (catalog.host.focusedPresetIdx - 6) * 96 * catalog.host.px)) - catalog.host.reach
            Behavior on contentY {
                enabled: !Kit.Tokens.reducedMotion
                NumberAnimation { duration: 120; easing.type: Easing.OutCubic }
            }
            delegate: Item {
                id: presetSlot
                required property int index
                required property var model
                readonly property var itemData: presetSlot.model.item
                width: presetFlick.width
                height: 88 * catalog.host.px
                Rectangle {
                    id: presetRow
                    readonly property bool isFocused: catalog.host.settings.shadersFocusZone === 4 && catalog.host.settings.shadersFocusedPreset === presetSlot.index
                    readonly property bool isSelected: presetSlot.itemData.selected === true
                    readonly property bool isFav: presetSlot.itemData.favourite === true
                    readonly property bool drawScan: presetSlot.itemData.scanlines === true
                    objectName: presetSlot.itemData.rowName ?? ""
                    x: catalog.host.reach
                    y: 0
                    width: 462 * catalog.host.px
                    height: 88 * catalog.host.px
                    radius: 16 * catalog.host.px
                    color: presetRow.isFocused ? Kit.Tokens.surfaceRaised : "transparent"
                    border.width: (!presetRow.isFocused && presetRow.isSelected) ? 1 * catalog.host.px : 0
                    border.color: ThemeInk.pillBorder
                    Kit.FocusRing {
                        objectName: presetSlot.itemData.ringName ?? ""
                        visible: presetRow.isFocused
                        anchors.fill: parent
                        radius: 16 * catalog.host.px
                        gap: 3 * catalog.host.px
                        thickness: 3 * catalog.host.px
                        bandRadius: 22 * catalog.host.px
                        glowColor: Kit.Tokens.glowColor
                        glowBlur: 34 * catalog.host.px
                        glowSpread: 8 * catalog.host.px
                        pixelScale: catalog.host.pixelScale
                    }
                    Rectangle {
                        id: swatchBox
                        x: 14 * catalog.host.px
                        y: 13 * catalog.host.px
                        width: 84 * catalog.host.px
                        height: 62 * catalog.host.px
                        radius: 8 * catalog.host.px
                        color: Kit.Tokens.inputSurface
                        clip: true
                        Rectangle {
                            x: 52 * catalog.host.px
                            y: 8 * catalog.host.px
                            width: 18 * catalog.host.px
                            height: 18 * catalog.host.px
                            color: Kit.Tokens.accent
                        }
                        Rectangle {
                            x: 0
                            y: 38 * catalog.host.px
                            width: swatchBox.width
                            height: 24 * catalog.host.px
                            color: Kit.Tokens.success
                        }
                        Repeater {
                            model: presetRow.drawScan ? 10 : 0
                            Rectangle {
                                id: scanBar
                                required property int index
                                x: 0
                                y: scanBar.index * 6 * catalog.host.px
                                width: swatchBox.width
                                height: 2 * catalog.host.px
                                color: ThemeInk.shadowSoft
                            }
                        }
                    }
                    CardLine {
                        id: pName
                        objectName: presetSlot.itemData.nameName ?? ""
                        x: 114 * catalog.host.px
                        y: 18.5 * catalog.host.px
                        width: (presetRow.isFav ? 292 : 326) * catalog.host.px
                        unit: catalog.host.px
                        boardLine: true
                        size: 21
                        weight: Font.DemiBold
                        color: Kit.Tokens.text
                        elide: Text.ElideRight
                        text: presetSlot.itemData.name ?? ""
                    }
                    CardLine {
                        id: pMeta
                        objectName: presetSlot.itemData.metaName ?? ""
                        x: 114 * catalog.host.px
                        y: 48.5 * catalog.host.px
                        width: Math.max(60 * catalog.host.px, pBadges.x - pMeta.x - 10 * catalog.host.px)
                        unit: catalog.host.px
                        boardLine: true
                        size: 16
                        weight: Font.Normal
                        color: Kit.Tokens.muted
                        elide: Text.ElideRight
                        text: presetSlot.itemData.meta ?? ""
                    }
                    Row {
                        id: pBadges
                        anchors.right: parent.right
                        anchors.rightMargin: 46 * catalog.host.px
                        y: 49 * catalog.host.px
                        spacing: 6 * catalog.host.px
                        CardLine {
                            objectName: "shaderRowCost." + presetSlot.index
                            anchors.verticalCenter: parent.verticalCenter
                            unit: catalog.host.px
                            boardLine: true
                            size: 12
                            family: Kit.Tokens.faceCode
                            color: ThemeInk.dim
                            text: presetSlot.itemData.gpuCost ?? ""
                        }
                        Rectangle {
                            objectName: "shaderRowSpirv." + presetSlot.index
                            anchors.verticalCenter: parent.verticalCenter
                            width: spirvTxt.width + 12 * catalog.host.px
                            height: 20 * catalog.host.px
                            radius: 10 * catalog.host.px
                            color: presetSlot.itemData.spirvCached === true ? ThemeInk.successFill : ThemeInk.glassPill
                            border.width: 1 * catalog.host.px
                            border.color: presetSlot.itemData.spirvCached === true ? ThemeInk.success : ThemeInk.hairline
                            CardLine {
                                id: spirvTxt
                                anchors.centerIn: parent
                                unit: catalog.host.px
                                boardLine: true
                                size: 10
                                weight: Font.Bold
                                color: presetSlot.itemData.spirvCached === true ? ThemeInk.success : Kit.Tokens.muted
                                text: presetSlot.itemData.spirvLabel ?? ""
                            }
                        }
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: catalog.host.settings.shadersFocusPreset(presetSlot.itemData.index ?? presetSlot.index, true)
                    }
                    Item {
                        id: starBtn
                        objectName: presetSlot.itemData.starName ?? ""
                        visible: presetRow.isFav || presetRow.isFocused
                        x: 422 * catalog.host.px
                        y: 32 * catalog.host.px
                        width: 24 * catalog.host.px
                        height: 24 * catalog.host.px
                        Shape {
                            id: starShape
                            readonly property real box: 24
                            width: starShape.box
                            height: starShape.box
                            scale: (24 * catalog.host.px) / starShape.box
                            transformOrigin: Item.TopLeft
                            preferredRendererType: Shape.CurveRenderer
                            ShapePath {
                                fillColor: presetRow.isFav ? ThemeInk.rose : "transparent"
                                strokeColor: presetRow.isFav ? ThemeInk.rose : ThemeInk.pillBorder
                                strokeWidth: 1.4
                                joinStyle: ShapePath.RoundJoin
                                startX: 12; startY: 3
                                PathLine { x: 14.6; y: 8.6 }
                                PathLine { x: 20.6; y: 9.3 }
                                PathLine { x: 16.1; y: 13.4 }
                                PathLine { x: 17.4; y: 19.4 }
                                PathLine { x: 12; y: 16.4 }
                                PathLine { x: 6.6; y: 19.4 }
                                PathLine { x: 7.9; y: 13.4 }
                                PathLine { x: 3.4; y: 9.3 }
                                PathLine { x: 9.4; y: 8.6 }
                                PathLine { x: 12; y: 3 }
                            }
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: catalog.host.settings.shadersToggleFavourite(presetSlot.itemData.index ?? presetSlot.index)
                        }
                    }
                }
            }
            CardLine {
                objectName: "presetEmptyText"
                visible: catalog.presetsModel.count === 0
                x: catalog.host.reach + 16 * catalog.host.px
                y: catalog.host.reach + 24 * catalog.host.px
                width: 430 * catalog.host.px
                unit: catalog.host.px
                boardLine: true
                size: 18
                weight: Font.Normal
                color: Kit.Tokens.muted
                wrapMode: Text.WordWrap
                text: catalog.host.model?.emptyListText ?? ""
            }
        }
    }
}
