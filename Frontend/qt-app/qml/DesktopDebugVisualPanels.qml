pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import EmuSen.Kit as Kit
import EmuSen.App

// Visual debug panels: Tile Atlas, Sprites/OAM, Tilemaps, Palettes, and VRAM/GFX output.
Item {
    id: panel
    required property var host

    // Panel 2: Tile Atlas (crisp nearest-neighbour image + BPP pills + letterbox-aware click-to-probe).
    ColumnLayout {
        visible: panel.host.activeTab === (panel.host.keys.tiles ?? "") && panel.host.panelNotice.length === 0
        anchors.fill: parent
        anchors.margins: Math.round(14 * panel.host.px)
        spacing: Math.round(10 * panel.host.px)

        RowLayout {
            Layout.fillWidth: true
            spacing: Math.round(8 * panel.host.px)
            Text {
                text: panel.host.labels.tileBppLabel ?? ""
                color: ThemeInk.muted
                font.family: Kit.Tokens.faceInterface
                font.pixelSize: Math.max(11, Math.round(12 * panel.host.px))
            }
            Repeater {
                model: panel.host.view.bppChoices ?? []
                delegate: DesktopDebugButton {
                    id: bppChip
                    required property int modelData
                    readonly property bool current: (panel.host.view.tileConfig?.bpp ?? 4) === bppChip.modelData
                    px: panel.host.px
                    btnHeight: 26
                    padX: 14
                    fontFamily: Kit.Tokens.faceCode
                    fillColor: bppChip.current ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                    borderColor: bppChip.current ? Kit.Tokens.accent : ThemeInk.hairline
                    textColor: bppChip.current ? Kit.Tokens.overAccent : ThemeInk.textStrong
                    text: String(bppChip.modelData)
                    onActivated: panel.host.debugModel.setTileBpp(bppChip.modelData)
                }
            }
            Item { Layout.fillWidth: true }
        }

        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            radius: Math.round(10 * panel.host.px)
            color: ThemeInk.surfaceRaised
            border.width: 1
            border.color: ThemeInk.hairline
            clip: true

            Image {
                id: tileAtlasImg
                anchors.centerIn: parent
                width: Math.min(parent.width - 16, Math.max(128, implicitWidth * 3))
                height: Math.min(parent.height - 16, Math.max(128, implicitHeight * 3))
                fillMode: Image.PreserveAspectFit
                smooth: false
                asynchronous: false
                source: panel.host.view.tileImageUrl ?? ""
                TapHandler {
                    onTapped: (eventPoint) => {
                        const cols = Math.max(1, panel.host.view.tileConfig?.cols ?? 16);
                        const rows = Math.max(1, panel.host.view.tileConfig?.rows ?? 1);
                        const pxW = Math.max(1, tileAtlasImg.paintedWidth);
                        const pxH = Math.max(1, tileAtlasImg.paintedHeight);
                        const ox = (tileAtlasImg.width - pxW) / 2;
                        const oy = (tileAtlasImg.height - pxH) / 2;
                        const col = Math.max(0, Math.min(cols - 1, Math.floor(((eventPoint.position.x - ox) / pxW) * cols)));
                        const row = Math.max(0, Math.min(rows - 1, Math.floor(((eventPoint.position.y - oy) / pxH) * rows)));
                        panel.host.debugModel.probeTile(col, row);
                    }
                }
            }
        }
    }

    // Panel 3: Sprites / OAM.
    ListView {
        visible: panel.host.activeTab === (panel.host.keys.sprites ?? "") && panel.host.panelNotice.length === 0
        anchors.fill: parent
        anchors.margins: Math.round(14 * panel.host.px)
        spacing: Math.round(6 * panel.host.px)
        clip: true
        model: panel.host.view.sprites ?? []
        delegate: Rectangle {
            id: sprRow
            required property int index
            required property var modelData
            readonly property bool selected: (panel.host.view.spriteCursor ?? 0) === sprRow.index
            width: ListView.view.width
            height: Math.round(34 * panel.host.px)
            radius: Math.round(7 * panel.host.px)
            color: sprRow.selected ? ThemeInk.glowWeak : ThemeInk.surfaceRaised
            border.width: 1
            border.color: sprRow.selected ? ThemeInk.corona : ThemeInk.hairline
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: Math.round(10 * panel.host.px)
                anchors.rightMargin: Math.round(10 * panel.host.px)
                Text {
                    text: sprRow.modelData.indexText ?? ""
                    color: ThemeInk.corona
                    font.family: Kit.Tokens.faceCode
                    font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                }
                Text {
                    Layout.fillWidth: true
                    text: sprRow.modelData.coordsText ?? ""
                    color: ThemeInk.text
                    font.family: Kit.Tokens.faceCode
                    font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                }
                Text {
                    visible: (sprRow.modelData.addrSummary ?? "").length > 0
                    text: sprRow.modelData.addrSummary ?? ""
                    color: ThemeInk.dim
                    font.family: Kit.Tokens.faceCode
                    font.pixelSize: Math.max(9, Math.round(10 * panel.host.px))
                }
                Text {
                    text: sprRow.modelData.tileHex ?? ""
                    color: ThemeInk.muted
                    font.family: Kit.Tokens.faceCode
                    font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                }
            }
            TapHandler {
                onTapped: panel.host.debugModel.selectSprite(sprRow.index)
            }
        }
    }

    // Panel 4: Tilemaps Grid.
    ColumnLayout {
        visible: panel.host.activeTab === (panel.host.keys.tilemaps ?? "") && panel.host.panelNotice.length === 0
        anchors.fill: parent
        anchors.margins: Math.round(14 * panel.host.px)
        spacing: Math.round(10 * panel.host.px)

        RowLayout {
            Layout.fillWidth: true
            spacing: Math.round(8 * panel.host.px)
            Text {
                text: panel.host.labels.tilemapHeading ?? ""
                color: ThemeInk.corona
                font.family: Kit.Tokens.faceInterface
                font.pixelSize: Math.max(12, Math.round(13 * panel.host.px))
                font.weight: Kit.Tokens.weightTitle
            }
            Flow {
                Layout.fillWidth: true
                spacing: Math.round(6 * panel.host.px)
                visible: (panel.host.view.tilemapLayers ?? []).length > 0
                Repeater {
                    model: panel.host.view.tilemapLayers ?? []
                    delegate: DesktopDebugButton {
                        id: deskLayerChip
                        required property int index
                        required property var modelData
                        readonly property bool selected: (panel.host.view.selectedTilemapLayer ?? 0) === deskLayerChip.index
                        px: panel.host.px
                        btnHeight: 24
                        padX: 16
                        fontMinPx: 9
                        fontScalePx: 10
                        fontWeight: Kit.Tokens.weightTitle
                        fillColor: deskLayerChip.selected ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                        borderColor: deskLayerChip.selected ? Kit.Tokens.accent : ThemeInk.hairline
                        textColor: deskLayerChip.selected ? Kit.Tokens.overAccent : ThemeInk.text
                        text: deskLayerChip.modelData.label ?? ""
                        onActivated: panel.host.debugModel.selectTilemapLayer(deskLayerChip.index)
                    }
                }
            }
            Text {
                visible: (panel.host.view.tilemap?.scrollText ?? "").length > 0
                text: panel.host.view.tilemap?.scrollText ?? ""
                color: ThemeInk.dim
                font.family: Kit.Tokens.faceCode
                font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
            }
            Text {
                text: panel.host.view.tilemap?.space ?? ""
                color: ThemeInk.muted
                font.family: Kit.Tokens.faceCode
                font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
            }
            Text {
                text: panel.host.view.tilemap?.baseHex ?? ""
                color: ThemeInk.textStrong
                font.family: Kit.Tokens.faceCode
                font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
            }
        }

        Flow {
            Layout.fillWidth: true
            spacing: Math.round(6 * panel.host.px)
            DesktopDebugButton {
                visible: panel.host.view.tilemap?.hasRendered ?? false
                px: panel.host.px
                btnHeight: 24
                padX: 14
                fontMinPx: 9
                fontScalePx: 10
                fillColor: (panel.host.view.tilemap?.renderedMode ?? false) ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                textColor: (panel.host.view.tilemap?.renderedMode ?? false) ? Kit.Tokens.overAccent : ThemeInk.text
                text: (panel.host.view.tilemap?.renderedMode ?? false) ? (panel.host.labels.tilemapRenderedOn ?? "") : (panel.host.labels.tilemapRenderedOff ?? "")
                onActivated: panel.host.debugModel.toggleTilemapRendered()
            }
            DesktopDebugButton {
                px: panel.host.px
                btnHeight: 24
                padX: 14
                fontMinPx: 9
                fontScalePx: 10
                fillColor: (panel.host.view.tilemap?.showScroll ?? true) ? ThemeInk.coronaSoft : ThemeInk.surfaceRaised
                text: (panel.host.view.tilemap?.showScroll ?? true) ? (panel.host.labels.tilemapScrollOn ?? "") : (panel.host.labels.tilemapScrollOff ?? "")
                onActivated: panel.host.debugModel.toggleTilemapScroll()
            }
            DesktopDebugButton {
                visible: panel.host.view.tilemap?.hasRendered ?? false
                px: panel.host.px
                btnHeight: 24
                padX: 14
                fontMinPx: 9
                fontScalePx: 10
                fillColor: (panel.host.view.tilemap?.showSprites ?? false) ? ThemeInk.coronaSoft : ThemeInk.surfaceRaised
                text: (panel.host.view.tilemap?.showSprites ?? false) ? (panel.host.labels.tilemapSpritesOn ?? "") : (panel.host.labels.tilemapSpritesOff ?? "")
                onActivated: panel.host.debugModel.toggleTilemapSprites()
            }
            DesktopDebugButton {
                visible: panel.host.view.tilemap?.hasRendered ?? false
                px: panel.host.px
                btnHeight: 24
                padX: 14
                fontMinPx: 9
                fontScalePx: 10
                fillColor: (panel.host.view.tilemap?.showGrid ?? false) ? ThemeInk.coronaSoft : ThemeInk.surfaceRaised
                text: (panel.host.view.tilemap?.showGrid ?? false) ? (panel.host.labels.tilemapGridOn ?? "") : (panel.host.labels.tilemapGridOff ?? "")
                onActivated: panel.host.debugModel.toggleTilemapGrid()
            }
        }

        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true

            Item {
                id: deskTmRender
                visible: (panel.host.view.tilemapImageUrl ?? "").length > 0
                readonly property real mapW: Math.max(1, panel.host.view.tilemap?.pixelW ?? 256)
                readonly property real mapH: Math.max(1, panel.host.view.tilemap?.pixelH ?? 256)
                readonly property real fitScale: Math.min((parent.width - 16) / mapW, (parent.height - 16) / mapH)
                anchors.centerIn: parent
                width: mapW * fitScale
                height: mapH * fitScale

                Image {
                    anchors.fill: parent
                    smooth: false
                    cache: false
                    source: panel.host.view.tilemapImageUrl ?? ""
                }
                Rectangle {
                    visible: (panel.host.view.tilemap?.showScroll ?? true) && !((panel.host.view.tilemap?.hasRendered ?? false) && (panel.host.view.tilemap?.renderedMode ?? false))
                    readonly property real sx: (((panel.host.view.tilemap?.scrollX ?? 0) % deskTmRender.mapW) + deskTmRender.mapW) % deskTmRender.mapW
                    readonly property real sy: (((panel.host.view.tilemap?.scrollY ?? 0) % deskTmRender.mapH) + deskTmRender.mapH) % deskTmRender.mapH
                    x: sx * deskTmRender.fitScale
                    y: sy * deskTmRender.fitScale
                    width: Math.min(deskTmRender.width - x, (panel.host.view.tilemap?.viewportW ?? 256) * deskTmRender.fitScale)
                    height: Math.min(deskTmRender.height - y, (panel.host.view.tilemap?.viewportH ?? 224) * deskTmRender.fitScale)
                    color: "transparent"
                    border.width: 2
                    border.color: ThemeInk.success
                }
                Rectangle {
                    x: (panel.host.view.tilemap?.cursorCol ?? 0) * 8 * deskTmRender.fitScale
                    y: (panel.host.view.tilemap?.cursorRow ?? 0) * 8 * deskTmRender.fitScale
                    width: 8 * deskTmRender.fitScale
                    height: 8 * deskTmRender.fitScale
                    color: "transparent"
                    border.width: 2
                    border.color: ThemeInk.corona
                }
                TapHandler {
                    onTapped: (pt) => panel.host.debugModel.probeTilemap(
                        Math.floor(pt.position.x / (8 * deskTmRender.fitScale)),
                        Math.floor(pt.position.y / (8 * deskTmRender.fitScale))
                    )
                }
            }

            Flickable {
                visible: (panel.host.view.tilemapImageUrl ?? "").length === 0
                anchors.fill: parent
                contentWidth: tmGrid.implicitWidth
                contentHeight: tmGrid.implicitHeight
                clip: true
                Grid {
                    id: tmGrid
                    columns: Math.max(1, panel.host.view.tilemap?.gridCols ?? 8)
                    spacing: Math.round(6 * panel.host.px)
                    Repeater {
                        model: panel.host.view.tilemap?.cells ?? []
                        delegate: Rectangle {
                            id: tmCell
                            required property var modelData
                            width: Math.round(96 * panel.host.px)
                            height: Math.round(48 * panel.host.px)
                            radius: Math.round(6 * panel.host.px)
                            color: ThemeInk.surfaceRaised
                            border.width: 1
                            border.color: ThemeInk.hairline
                            ColumnLayout {
                                anchors.centerIn: parent
                                spacing: 2
                                Text {
                                    text: tmCell.modelData.addrHex ?? ""
                                    color: ThemeInk.corona
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(9, Math.round(10 * panel.host.px))
                                }
                                Text {
                                    text: tmCell.modelData.text ?? ""
                                    color: ThemeInk.text
                                    font.family: Kit.Tokens.faceCode
                                    font.pixelSize: Math.max(9, Math.round(10 * panel.host.px))
                                }
                            }
                            TapHandler {
                                onTapped: panel.host.debugModel.probeTilemap(tmCell.modelData.col ?? 0, tmCell.modelData.row ?? 0)
                            }
                        }
                    }
                }
            }
        }
    }

    // Panel 5: Palettes Swatches & Bank Image.
    ColumnLayout {
        visible: panel.host.activeTab === (panel.host.keys.palettes ?? "") && panel.host.panelNotice.length === 0
        anchors.fill: parent
        anchors.margins: Math.round(14 * panel.host.px)
        spacing: Math.round(8 * panel.host.px)
        Image {
            visible: (panel.host.view.paletteImageUrl ?? "").length > 0
            Layout.fillWidth: true
            Layout.preferredHeight: Math.round(84 * panel.host.px)
            fillMode: Image.PreserveAspectFit
            smooth: false
            asynchronous: false
            source: panel.host.view.paletteImageUrl ?? ""
        }
        ListView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: Math.round(6 * panel.host.px)
            model: panel.host.view.palettes ?? []
            delegate: Rectangle {
                id: palRow
                required property int index
                required property var modelData
                readonly property bool selected: (panel.host.view.paletteCursor ?? 0) === palRow.index
                width: ListView.view.width
                height: Math.round(38 * panel.host.px)
                radius: Math.round(7 * panel.host.px)
                color: palRow.selected ? ThemeInk.glowWeak : ThemeInk.surfaceRaised
                border.width: 1
                border.color: palRow.selected ? ThemeInk.corona : ThemeInk.hairline
                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: Math.round(10 * panel.host.px)
                    anchors.rightMargin: Math.round(10 * panel.host.px)
                    spacing: Math.round(8 * panel.host.px)
                    Text {
                        text: palRow.modelData.title ?? ""
                        color: ThemeInk.corona
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                    }
                    Row {
                        spacing: Math.round(3 * panel.host.px)
                        Repeater {
                            model: palRow.modelData.swatches ?? []
                            delegate: Rectangle {
                                id: swBox
                                required property var modelData
                                width: Math.round(16 * panel.host.px)
                                height: Math.round(16 * panel.host.px)
                                radius: Math.round(3 * panel.host.px)
                                color: swBox.modelData.css ?? ThemeInk.surfaceRaised
                            }
                        }
                    }
                    Item { Layout.fillWidth: true }
                    Text {
                        text: palRow.modelData.countText ?? ""
                        color: ThemeInk.dim
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(9, Math.round(10 * panel.host.px))
                    }
                }
                TapHandler {
                    onTapped: panel.host.debugModel.selectPalette(palRow.index)
                }
            }
        }
    }

    // Panel 6: VRAM / GFX Framebuffer Output.
    ColumnLayout {
        visible: panel.host.activeTab === (panel.host.keys.gfx ?? "") && panel.host.panelNotice.length === 0
        anchors.fill: parent
        anchors.margins: Math.round(14 * panel.host.px)
        spacing: Math.round(8 * panel.host.px)
        RowLayout {
            Layout.fillWidth: true
            spacing: Math.round(8 * panel.host.px)
            Text {
                text: panel.host.labels.gfxHeading ?? ""
                color: ThemeInk.corona
                font.family: Kit.Tokens.faceInterface
                font.pixelSize: Math.max(12, Math.round(13 * panel.host.px))
                font.weight: Kit.Tokens.weightTitle
            }
            Flow {
                Layout.fillWidth: true
                spacing: Math.round(6 * panel.host.px)
                visible: (panel.host.view.gfxViews ?? []).length > 0
                Repeater {
                    model: panel.host.view.gfxViews ?? []
                    delegate: DesktopDebugButton {
                        id: deskGfxChip
                        required property var modelData
                        readonly property bool selected: (panel.host.view.selectedGfxView ?? "") === (deskGfxChip.modelData.id ?? "")
                        px: panel.host.px
                        btnHeight: 24
                        padX: 16
                        fontMinPx: 9
                        fontScalePx: 10
                        fontWeight: Kit.Tokens.weightTitle
                        fillColor: deskGfxChip.selected ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                        borderColor: deskGfxChip.selected ? Kit.Tokens.accent : ThemeInk.hairline
                        textColor: deskGfxChip.selected ? Kit.Tokens.overAccent : ThemeInk.text
                        text: deskGfxChip.modelData.label ?? ""
                        onActivated: panel.host.debugModel.selectGfxView(deskGfxChip.modelData.id ?? "")
                    }
                }
            }
            Text {
                visible: panel.host.view.gfxView?.hasSummary ?? false
                text: panel.host.view.gfxView?.summary ?? ""
                color: ThemeInk.dim
                font.family: Kit.Tokens.faceCode
                font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
            }
            Text {
                text: panel.host.view.gfxMeta?.space ?? ""
                color: ThemeInk.muted
                font.family: Kit.Tokens.faceCode
                font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
            }
            Text {
                text: panel.host.view.gfxMeta?.frameText ?? ""
                color: ThemeInk.textStrong
                font.family: Kit.Tokens.faceCode
                font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
            }
        }
        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            radius: Math.round(10 * panel.host.px)
            color: ThemeInk.surfaceRaised
            border.width: 1
            border.color: ThemeInk.hairline
            Image {
                visible: !(panel.host.view.gfxView?.isCommands ?? false)
                anchors.fill: parent
                anchors.margins: Math.round(8 * panel.host.px)
                fillMode: Image.PreserveAspectFit
                smooth: false
                asynchronous: false
                source: panel.host.view.gfxView?.imageUrl ?? panel.host.view.frameImageUrl ?? ""
            }
            ListView {
                visible: panel.host.view.gfxView?.isCommands ?? false
                anchors.fill: parent
                anchors.margins: Math.round(8 * panel.host.px)
                clip: true
                spacing: Math.round(4 * panel.host.px)
                model: panel.host.view.gfxView?.entries ?? []
                delegate: Rectangle {
                    id: deskCmdRow
                    required property int index
                    required property var modelData
                    width: ListView.view.width
                    height: Math.round(28 * panel.host.px)
                    radius: Math.round(5 * panel.host.px)
                    color: ThemeInk.surface
                    border.width: 1
                    border.color: ThemeInk.hairline
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.left: parent.left
                        anchors.leftMargin: Math.round(8 * panel.host.px)
                        anchors.right: parent.right
                        anchors.rightMargin: Math.round(8 * panel.host.px)
                        elide: Text.ElideRight
                        text: deskCmdRow.modelData.summary ?? ""
                        color: ThemeInk.textStrong
                        font.family: Kit.Tokens.faceCode
                        font.pixelSize: Math.max(10, Math.round(11 * panel.host.px))
                    }
                    TapHandler {
                        onTapped: panel.host.debugModel.selectGfxCommand(deskCmdRow.index)
                    }
                }
            }
            Text {
                visible: (panel.host.view.gfxView?.isCommands ?? false) && (panel.host.view.gfxView?.entries ?? []).length === 0
                anchors.centerIn: parent
                text: panel.host.labels.noCommandsLabel ?? ""
                color: ThemeInk.muted
                font.family: Kit.Tokens.faceInterface
                font.pixelSize: Math.max(11, Math.round(12 * panel.host.px))
            }
        }
    }
}
