pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// PPU and GPU stage panels: Tilemaps, Tiles, Sprites, Palettes, and Graphics Pipeline.
Item {
    id: stage
    required property var host

    EclipseListModel { id: spritesModel; rows: stage.host.debugModel.spritesRowsJson }
    EclipseListModel { id: palettesModel; rows: stage.host.debugModel.palettesRowsJson }
    EclipseListModel { id: gfxCmdModel; rows: stage.host.debugModel.gfxCommandsRowsJson }

    // 8. PPU TILEMAPS (Full RGBA rendered canvas + scroll viewport + sprite/grid overlays + high-contrast reticle).
    ColumnLayout {
        objectName: "debugEclipseTilemaps"
        visible: stage.host.activeTab === (stage.host.keys.tilemaps ?? "") && stage.host.panelNotice.length === 0
        anchors.fill: parent
        spacing: 10 * stage.host.boardUnit

        Flow {
            Layout.fillWidth: true
            spacing: 8 * stage.host.boardUnit
            Repeater {
                model: stage.host.view.tilemapLayers ?? []
                delegate: DebugEclipseActionPill {
                    id: tmLayerBtn
                    required property int index
                    required property var modelData
                    boardUnit: stage.host.boardUnit
                    text: tmLayerBtn.modelData.label ?? ""
                    active: (stage.host.view.selectedTilemapLayer ?? 0) === tmLayerBtn.index
                    onTriggered: stage.host.debugModel.selectTilemapLayer(tmLayerBtn.index)
                }
            }
            DebugEclipseActionPill {
                objectName: "debugEclipseTilemapRenderedBtn"
                visible: stage.host.view.tilemap?.hasRendered ?? false
                boardUnit: stage.host.boardUnit
                text: (stage.host.view.tilemap?.renderedMode ?? false) ? (stage.host.labels.tilemapRenderedOn ?? "") : (stage.host.labels.tilemapRenderedOff ?? "")
                active: stage.host.view.tilemap?.renderedMode ?? false
                onTriggered: stage.host.debugModel.toggleTilemapRendered()
            }
            DebugEclipseActionPill {
                objectName: "debugEclipseTilemapScrollBtn"
                boardUnit: stage.host.boardUnit
                text: (stage.host.view.tilemap?.showScroll ?? true) ? (stage.host.labels.tilemapScrollOn ?? "") : (stage.host.labels.tilemapScrollOff ?? "")
                active: stage.host.view.tilemap?.showScroll ?? true
                onTriggered: stage.host.debugModel.toggleTilemapScroll()
            }
            DebugEclipseActionPill {
                objectName: "debugEclipseTilemapSpritesBtn"
                visible: stage.host.view.tilemap?.hasRendered ?? false
                boardUnit: stage.host.boardUnit
                text: (stage.host.view.tilemap?.showSprites ?? false) ? (stage.host.labels.tilemapSpritesOn ?? "") : (stage.host.labels.tilemapSpritesOff ?? "")
                active: stage.host.view.tilemap?.showSprites ?? false
                onTriggered: stage.host.debugModel.toggleTilemapSprites()
            }
            DebugEclipseActionPill {
                objectName: "debugEclipseTilemapGridBtn"
                visible: stage.host.view.tilemap?.hasRendered ?? false
                boardUnit: stage.host.boardUnit
                text: (stage.host.view.tilemap?.showGrid ?? false) ? (stage.host.labels.tilemapGridOn ?? "") : (stage.host.labels.tilemapGridOff ?? "")
                active: stage.host.view.tilemap?.showGrid ?? false
                onTriggered: stage.host.debugModel.toggleTilemapGrid()
            }
            CardLine {
                unit: stage.host.boardUnit
                boardLine: true
                text: stage.host.view.tilemap?.scrollText ?? ""
                size: 14
                color: ThemeInk.corona
            }
            CardLine {
                unit: stage.host.boardUnit
                boardLine: true
                text: stage.host.view.tilemap?.text ?? ""
                size: 13
                color: ThemeInk.muted
            }
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            radius: 14 * stage.host.boardUnit
            color: Kit.Tokens.voidFill
            border.width: Math.max(1, 1 * stage.host.boardUnit)
            border.color: ThemeInk.hairline
            clip: true

            // Full RGBA Rendered Tilemap Canvas with Scroll Viewport & Selection Reticle
            Item {
                id: tmRenderWrap
                visible: (stage.host.view.tilemapImageUrl ?? "").length > 0
                readonly property real mapW: Math.max(1, stage.host.view.tilemap?.pixelW ?? 256)
                readonly property real mapH: Math.max(1, stage.host.view.tilemap?.pixelH ?? 256)
                readonly property real fitScale: Math.min((parent.width - 24 * stage.host.boardUnit) / mapW, (parent.height - 24 * stage.host.boardUnit) / mapH)
                anchors.centerIn: parent
                width: mapW * fitScale
                height: mapH * fitScale

                Image {
                    objectName: "debugEclipseTilemapImage"
                    anchors.fill: parent
                    smooth: false
                    cache: false
                    source: stage.host.view.tilemapImageUrl ?? ""
                }

                // Live Scroll Viewport Overlay Box (hidden when scroll toggle is off or compositor draws it)
                Rectangle {
                    objectName: "debugEclipseTilemapScrollBox"
                    visible: (stage.host.view.tilemap?.showScroll ?? true) && !((stage.host.view.tilemap?.hasRendered ?? false) && (stage.host.view.tilemap?.renderedMode ?? false))
                    readonly property real sx: (((stage.host.view.tilemap?.scrollX ?? 0) % tmRenderWrap.mapW) + tmRenderWrap.mapW) % tmRenderWrap.mapW
                    readonly property real sy: (((stage.host.view.tilemap?.scrollY ?? 0) % tmRenderWrap.mapH) + tmRenderWrap.mapH) % tmRenderWrap.mapH
                    x: sx * tmRenderWrap.fitScale
                    y: sy * tmRenderWrap.fitScale
                    width: Math.min(tmRenderWrap.width - x, (stage.host.view.tilemap?.viewportW ?? 256) * tmRenderWrap.fitScale)
                    height: Math.min(tmRenderWrap.height - y, (stage.host.view.tilemap?.viewportH ?? 224) * tmRenderWrap.fitScale)
                    color: "transparent"
                    border.width: Math.max(2, 2 * stage.host.boardUnit)
                    border.color: ThemeInk.success
                }

                // High-Contrast Selection Reticle on (cursorCol, cursorRow)
                Rectangle {
                    objectName: "debugEclipseTilemapReticle"
                    x: (stage.host.view.tilemap?.cursorCol ?? 0) * 8 * tmRenderWrap.fitScale
                    y: (stage.host.view.tilemap?.cursorRow ?? 0) * 8 * tmRenderWrap.fitScale
                    width: 8 * tmRenderWrap.fitScale
                    height: 8 * tmRenderWrap.fitScale
                    color: "transparent"
                    border.width: Math.max(2, 2.5 * stage.host.boardUnit)
                    border.color: ThemeInk.corona
                }

                TapHandler {
                    onTapped: (pt) => stage.host.debugModel.probeTilemap(
                        Math.floor(pt.position.x / (8 * tmRenderWrap.fitScale)),
                        Math.floor(pt.position.y / (8 * tmRenderWrap.fitScale))
                    )
                }
            }

            // Fallback cell grid when core does not expose tile pixel synthesis
            Grid {
                visible: (stage.host.view.tilemapImageUrl ?? "").length === 0
                anchors.centerIn: parent
                columns: Math.max(1, Math.min(8, stage.host.view.tilemap?.gridCols ?? 8))
                spacing: 6 * stage.host.boardUnit
                Repeater {
                    model: (stage.host.view.tilemap?.cells ?? []).slice(0, 64)
                    delegate: Rectangle {
                        id: tmCellFallback
                        required property var modelData
                        readonly property bool selected: (stage.host.view.tilemap?.cursorCol ?? 0) === (tmCellFallback.modelData.col ?? -1)
                            && (stage.host.view.tilemap?.cursorRow ?? 0) === (tmCellFallback.modelData.row ?? -1)
                        width: 108 * stage.host.boardUnit
                        height: 44 * stage.host.boardUnit
                        radius: 8 * stage.host.boardUnit
                        color: tmCellFallback.selected ? ThemeInk.coronaSoft : Kit.Tokens.surfaceRaised
                        border.width: Math.max(1, (tmCellFallback.selected ? 2 : 1) * stage.host.boardUnit)
                        border.color: tmCellFallback.selected ? ThemeInk.corona : ThemeInk.hairline
                        Text {
                            anchors.centerIn: parent
                            text: tmCellFallback.modelData.text ?? ""
                            color: Kit.Tokens.textStrong
                            font.family: Kit.Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(12 * stage.host.boardUnit))
                        }
                        TapHandler {
                            onTapped: stage.host.debugModel.probeTilemap(tmCellFallback.modelData.col ?? 0, tmCellFallback.modelData.row ?? 0)
                        }
                    }
                }
            }
        }
    }

    // 9. PPU TILES VIEWER (BPP + Palette Bank + Zoom + Visible Reticle).
    ColumnLayout {
        objectName: "debugEclipseTiles"
        visible: stage.host.activeTab === (stage.host.keys.tiles ?? "") && stage.host.panelNotice.length === 0
        anchors.fill: parent
        spacing: 10 * stage.host.boardUnit

        Row {
            objectName: "debugEclipseBppBar"
            spacing: 8 * stage.host.boardUnit
            Repeater {
                model: stage.host.view.bppChoices ?? []
                delegate: DebugEclipseActionPill {
                    id: bppBtn
                    required property var modelData
                    boardUnit: stage.host.boardUnit
                    text: bppBtn.modelData + (stage.host.view.tileConfig?.bppSuffix ?? "")
                    active: (stage.host.view.tileConfig?.bpp ?? 4) === bppBtn.modelData
                    onTriggered: stage.host.debugModel.setTileBpp(bppBtn.modelData)
                }
            }
            DebugEclipseActionPill {
                visible: (stage.host.view.tileConfig?.paletteCount ?? 0) > 1
                boardUnit: stage.host.boardUnit
                text: stage.host.view.tileConfig?.paletteLabel ?? ""
                onTriggered: stage.host.debugModel.setTilePalette(((stage.host.view.tileConfig?.palette ?? 0) + 1) % Math.max(1, stage.host.view.tileConfig?.paletteCount ?? 1))
            }
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            radius: 14 * stage.host.boardUnit
            color: Kit.Tokens.voidFill
            border.width: Math.max(1, 1 * stage.host.boardUnit)
            border.color: ThemeInk.hairline
            clip: true

            Item {
                id: tileAtlasWrap
                readonly property real cols: Math.max(1, stage.host.view.tileConfig?.cols ?? 16)
                readonly property real rows: Math.max(1, stage.host.view.tileConfig?.rows ?? 8)
                readonly property real cellPx: Math.min((parent.width - 28 * stage.host.boardUnit) / cols, (parent.height - 28 * stage.host.boardUnit) / rows)
                anchors.centerIn: parent
                width: cols * cellPx
                height: rows * cellPx

                Image {
                    objectName: "debugEclipseTileImage"
                    anchors.fill: parent
                    smooth: false
                    cache: false
                    source: stage.host.view.tileImageUrl ?? ""
                }

                // High-Contrast Tile Selection Reticle
                Rectangle {
                    objectName: "debugEclipseTileReticle"
                    x: (stage.host.view.tileConfig?.cursorCol ?? 0) * tileAtlasWrap.cellPx
                    y: (stage.host.view.tileConfig?.cursorRow ?? 0) * tileAtlasWrap.cellPx
                    width: tileAtlasWrap.cellPx
                    height: tileAtlasWrap.cellPx
                    color: "transparent"
                    border.width: Math.max(2, 2.5 * stage.host.boardUnit)
                    border.color: ThemeInk.corona
                }

                TapHandler {
                    onTapped: (pt) => stage.host.debugModel.probeTile(
                        Math.floor(pt.position.x / tileAtlasWrap.cellPx),
                        Math.floor(pt.position.y / tileAtlasWrap.cellPx)
                    )
                }
            }
        }
    }

    // 10. PPU SPRITES VIEWER (256x240 Screen Bounding-Box Canvas + Visual Sprite Thumbnails).
    RowLayout {
        objectName: "debugEclipseSprites"
        visible: stage.host.activeTab === (stage.host.keys.sprites ?? "") && stage.host.panelNotice.length === 0
        anchors.fill: parent
        spacing: 14 * stage.host.boardUnit

        // Left: 256x240 Screen-Space Sprite Layout Canvas
        Rectangle {
            Layout.preferredWidth: 340 * stage.host.boardUnit
            Layout.fillHeight: true
            radius: 14 * stage.host.boardUnit
            color: Kit.Tokens.inputSurface
            border.width: Math.max(1, 1 * stage.host.boardUnit)
            border.color: ThemeInk.hairline
            clip: true

            Column {
                anchors.fill: parent
                anchors.margins: 12 * stage.host.boardUnit
                spacing: 10 * stage.host.boardUnit

                CardLine { unit: stage.host.boardUnit; boardLine: true; text: stage.host.labels.screenPreviewLabel ?? ""; size: 13; weight: Font.Bold; color: ThemeInk.corona }

                Rectangle {
                    id: spScreenBox
                    width: parent.width
                    height: Math.round(parent.width * 240 / 256)
                    radius: 8 * stage.host.boardUnit
                    color: Kit.Tokens.voidFill
                    border.width: Math.max(1, 1 * stage.host.boardUnit)
                    border.color: ThemeInk.hairline
                    clip: true

                    Repeater {
                        model: spritesModel
                        delegate: Rectangle {
                            id: spBox
                            required property int index
                            required property var item
                            readonly property bool sel: (stage.host.view.spriteCursor ?? 0) === spBox.index
                            visible: spBox.item.onScreen ?? false
                            x: (spBox.item.x ?? 0) * (spScreenBox.width / 256)
                            y: (spBox.item.y ?? 0) * (spScreenBox.height / 240)
                            width: Math.max(4, (spBox.item.width ?? 8) * (spScreenBox.width / 256))
                            height: Math.max(4, (spBox.item.height ?? 8) * (spScreenBox.height / 240))
                            color: spBox.sel ? Qt.alpha(ThemeInk.corona, 0.35) : Qt.alpha(Kit.Tokens.accent, 0.16)
                            border.width: Math.max(1, (spBox.sel ? 2 : 1) * stage.host.boardUnit)
                            border.color: spBox.sel ? ThemeInk.corona : Kit.Tokens.accent
                        }
                    }
                }
            }
        }

        // Right: Visual Sprite Thumbnail Card Grid (scroll-retaining EclipseListModel)
        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            radius: 14 * stage.host.boardUnit
            color: Kit.Tokens.inputSurface
            border.width: Math.max(1, 1 * stage.host.boardUnit)
            border.color: ThemeInk.hairline
            clip: true

            GridView {
                id: spGridView
                anchors.fill: parent
                anchors.margins: 10 * stage.host.boardUnit
                clip: true
                cellWidth: Math.floor(spGridView.width / 4)
                cellHeight: 96 * stage.host.boardUnit
                model: spritesModel
                delegate: Item {
                    id: spCard
                    required property int index
                    required property var item
                    readonly property bool selected: (stage.host.view.spriteCursor ?? 0) === spCard.index
                    width: spGridView.cellWidth
                    height: spGridView.cellHeight

                    Rectangle {
                        anchors.fill: parent
                        anchors.margins: 4 * stage.host.boardUnit
                        radius: 10 * stage.host.boardUnit
                        color: spCard.selected ? ThemeInk.coronaSoft : Kit.Tokens.surfaceRaised
                        border.width: Math.max(1, (spCard.selected ? 2 : 1) * stage.host.boardUnit)
                        border.color: spCard.selected ? ThemeInk.corona : ThemeInk.hairline
                        opacity: (spCard.item.onScreen ?? true) ? 1.0 : 0.48

                        Row {
                            anchors.fill: parent
                            anchors.margins: 8 * stage.host.boardUnit
                            spacing: 8 * stage.host.boardUnit

                            Rectangle {
                                width: 48 * stage.host.boardUnit
                                height: 48 * stage.host.boardUnit
                                anchors.verticalCenter: parent.verticalCenter
                                radius: 6 * stage.host.boardUnit
                                color: Kit.Tokens.voidFill
                                Image {
                                    anchors.fill: parent
                                    anchors.margins: 2 * stage.host.boardUnit
                                    fillMode: Image.PreserveAspectFit
                                    smooth: false
                                    cache: false
                                    source: spCard.item.thumbUrl ?? ""
                                }
                            }

                            Column {
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width - 60 * stage.host.boardUnit
                                spacing: 2 * stage.host.boardUnit
                                Text {
                                    text: spCard.item.indexText ?? ""
                                    color: ThemeInk.corona
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(12 * stage.host.boardUnit))
                                    font.weight: Font.Bold
                                }
                                Text {
                                    width: parent.width
                                    text: spCard.item.coordsText ?? ""
                                    color: Kit.Tokens.textStrong
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(9, Math.round(11 * stage.host.boardUnit))
                                    elide: Text.ElideRight
                                }
                                Text {
                                    width: parent.width
                                    text: spCard.item.tileHex ?? ""
                                    color: ThemeInk.muted
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(9, Math.round(11 * stage.host.boardUnit))
                                    elide: Text.ElideRight
                                }
                            }
                        }

                        TapHandler {
                            onTapped: stage.host.debugModel.selectSprite(spCard.index)
                        }
                    }
                }
            }
        }
    }

    // 11. PPU PALETTES VIEWER (Per-swatch cursor selection).
    ListView {
        id: palListView
        objectName: "debugEclipsePalettes"
        visible: stage.host.activeTab === (stage.host.keys.palettes ?? "") && stage.host.panelNotice.length === 0
        anchors.fill: parent
        clip: true
        spacing: 10 * stage.host.boardUnit
        model: palettesModel
        delegate: Rectangle {
            id: palBankRow
            required property int index
            required property var item
            readonly property bool activeBank: (stage.host.view.paletteCursor ?? 0) === palBankRow.index
            width: palListView.width
            height: palBankCol.implicitHeight + 22 * stage.host.boardUnit
            radius: 12 * stage.host.boardUnit
            color: Kit.Tokens.inputSurface
            border.width: Math.max(1, (palBankRow.activeBank ? 2 : 1) * stage.host.boardUnit)
            border.color: palBankRow.activeBank ? ThemeInk.corona : ThemeInk.hairline

            Column {
                id: palBankCol
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.margins: 12 * stage.host.boardUnit
                spacing: 8 * stage.host.boardUnit

                RowLayout {
                    width: parent.width
                    CardLine { unit: stage.host.boardUnit; boardLine: true; text: palBankRow.item.title ?? ""; size: 14; weight: Font.Bold; color: ThemeInk.corona }
                    Item { Layout.fillWidth: true }
                    CardLine { unit: stage.host.boardUnit; boardLine: true; text: palBankRow.item.countText ?? ""; size: 12; color: ThemeInk.muted }
                }

                Flow {
                    width: parent.width
                    spacing: 6 * stage.host.boardUnit
                    Repeater {
                        model: palBankRow.item.swatches ?? []
                        delegate: Rectangle {
                            id: swCell
                            required property int index
                            required property var modelData
                            readonly property bool sel: palBankRow.activeBank && (stage.host.view.paletteSwatchCursor ?? 0) === swCell.index
                            width: 46 * stage.host.boardUnit
                            height: 40 * stage.host.boardUnit
                            radius: 6 * stage.host.boardUnit
                            color: swCell.modelData.css ?? Kit.Tokens.voidFill
                            border.width: Math.max(1, (swCell.sel ? 3 : 1) * stage.host.boardUnit)
                            border.color: swCell.sel ? ThemeInk.corona : ThemeInk.hairline
                            TapHandler {
                                onTapped: stage.host.debugModel.selectPaletteSwatch(palBankRow.index, swCell.index)
                            }
                        }
                    }
                }
            }
        }
    }

    // 12. VRAM / 3D GPU PIPELINE VIEWER.
    ColumnLayout {
        objectName: "debugEclipseGfx"
        visible: stage.host.activeTab === (stage.host.keys.gfx ?? "") && stage.host.panelNotice.length === 0
        anchors.fill: parent
        spacing: 10 * stage.host.boardUnit

        Row {
            spacing: 8 * stage.host.boardUnit
            Repeater {
                model: stage.host.view.gfxViews ?? []
                delegate: DebugEclipseActionPill {
                    id: gvChip
                    required property var modelData
                    boardUnit: stage.host.boardUnit
                    text: gvChip.modelData.label ?? ""
                    active: (stage.host.view.selectedGfxView ?? "") === (gvChip.modelData.id ?? "")
                    onTriggered: stage.host.debugModel.selectGfxView(gvChip.modelData.id ?? "")
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            radius: 14 * stage.host.boardUnit
            color: Kit.Tokens.voidFill
            border.width: Math.max(1, 1 * stage.host.boardUnit)
            border.color: ThemeInk.hairline
            clip: true

            Image {
                visible: !(stage.host.view.gfxView?.isCommands ?? false)
                anchors.fill: parent
                anchors.margins: 12 * stage.host.boardUnit
                fillMode: Image.PreserveAspectFit
                smooth: false
                cache: false
                source: stage.host.view.frameImageUrl ?? ""
            }

            ListView {
                id: gfxCmdList
                visible: stage.host.view.gfxView?.isCommands ?? false
                anchors.fill: parent
                anchors.margins: 10 * stage.host.boardUnit
                clip: true
                spacing: 4 * stage.host.boardUnit
                model: gfxCmdModel
                delegate: Rectangle {
                    id: gRow
                    required property int index
                    required property var item
                    readonly property bool selected: (stage.host.view.gfxCmdCursor ?? 0) === gRow.index
                    width: gfxCmdList.width
                    height: 32 * stage.host.boardUnit
                    radius: 6 * stage.host.boardUnit
                    color: gRow.selected ? ThemeInk.coronaSoft : Kit.Tokens.surfaceRaised
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.margins: 10 * stage.host.boardUnit
                        text: gRow.item.summary ?? ""
                        color: Kit.Tokens.textStrong
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(10, Math.round(13 * stage.host.boardUnit))
                        elide: Text.ElideRight
                    }
                    TapHandler {
                        onTapped: stage.host.debugModel.selectGfxCommand(gRow.index)
                    }
                }
            }
        }
    }
}
