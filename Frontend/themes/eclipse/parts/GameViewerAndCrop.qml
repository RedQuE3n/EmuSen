pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Theme

// Media Viewer (picture, clip, manual) and This game's crop subpages for Eclipse 2.0 Game screen.
Item {
    id: vc
    required property real unit
    required property real pixelScale
    required property real margin
    required property var controller
    required property bool inViewer
    required property bool inCrop
    readonly property alias viewerFocusItem: viewerScope
    readonly property bool cropActiveFocus: cropBox.activeFocus
    readonly property Item focusedCropItem: (cropRows.currentItem as CropRowSlot)?.rowItem ?? (cropRows.itemAtIndex(Page.focusedContent) as CropRowSlot)?.rowItem ?? (cropRows.itemAtIndex(0) as CropRowSlot)?.rowItem ?? null
    signal focusTrail()
    signal focusViewer()
    signal focusCrop(int at, int reason)

    anchors.fill: parent

    Ink {
        id: ink
    }
    GameInk {
        id: own
    }

    onFocusViewer: viewerScope.forceActiveFocus()

    onFocusCrop: (at, reason) => {
        const idx = Math.min(Math.max(at, 0), Math.max(cropRows.count - 1, 0))
        cropRows.positionViewAtIndex(idx, ListView.Contain)
        cropRows.currentIndex = idx
        const item = (cropRows.currentItem as CropRowSlot)?.rowItem ?? (cropRows.itemAtIndex(idx) as CropRowSlot)?.rowItem
        item?.forceActiveFocus(reason)
    }

    // Media Viewer: picture, clip or manual on black ground with bottom caption bar (EclipseGameViewer:20-37).
    FocusScope {
        id: viewerScope
        objectName: "viewerScope"
        visible: vc.inViewer
        anchors.fill: parent
        onVisibleChanged: if (viewerScope.visible) viewerScope.forceActiveFocus()
        Keys.onPressed: (event) => event.accepted = Actions.pageViewKey(event.key, event.modifiers)
        Item {
            id: viewerArea
            objectName: "viewerArea"
            x: 0
            y: 34 * vc.unit
            width: vc.width
            height: 990 * vc.unit
            Image {
                objectName: "viewerPicture"
                anchors.fill: parent
                visible: Page.viewKind === 0
                source: vc.inViewer && Page.viewKind === 0 ? Page.viewSource : ""
                fillMode: Image.PreserveAspectFit
                asynchronous: true
            }
            // Transparent clip stage (host ThemeHost renders Kit.VideoTile behind viewerScope when viewKind === 1); fallback still if source is empty.
            Item {
                objectName: "viewerClip"
                anchors.fill: parent
                visible: Page.viewKind === 1
                Image {
                    anchors.fill: parent
                    visible: Page.viewSource.length === 0 && Page.hero.length > 0
                    source: Page.hero
                    fillMode: Image.PreserveAspectFit
                    asynchronous: true
                }
            }
            Loader {
                id: viewerManualLoader
                anchors.fill: parent
                active: vc.inViewer && Page.viewKind === 2
                sourceComponent: PdfPage {
                    id: viewerManual
                    objectName: "viewerManual"
                    readonly property real fit: pageSize.width > 0 && pageSize.height > 0 ? Math.min(viewerManualLoader.width / pageSize.width, viewerManualLoader.height / pageSize.height) : 0
                    readonly property real zoom: 1 + Page.viewZoom * 0.5
                    source: Page.viewManual
                    page: Page.viewPage
                    width: pageSize.width * fit * zoom
                    height: pageSize.height * fit * zoom
                    x: (viewerManualLoader.width - width) / 2 - Page.viewPanX * viewerManualLoader.width / 8
                    y: (viewerManualLoader.height - height) / 2 - Page.viewPanY * viewerManualLoader.width / 8
                    onPagesChanged: Actions.pageViewPages(viewerManual.pages)
                }
            }
        }
        Rectangle {
            id: viewerBar
            objectName: "viewerBar"
            x: 0
            y: 1068 * vc.unit
            width: vc.width
            height: 132 * vc.unit
            color: Tokens.surface
            Rectangle {
                objectName: "viewerRule"
                x: 0
                y: 0
                width: parent.width
                height: 2 * vc.unit
                color: Tokens.rule
            }
        }
        Line {
            objectName: "viewerCaption"
            unit: vc.unit
            x: vc.margin
            y: 1112 * vc.unit - height
            width: vc.width - 2 * vc.margin
            boardLine: true
            text: Page.viewCaption
            color: Tokens.textStrong
            size: 22
            weight: Font.Normal
            elide: Text.ElideRight
        }
    }

    // This game's crop: 5 rows on left (700px) and 904x678 live shaded preview on right (EclipseGameCrop:43-65).
    FocusScope {
        id: cropBox
        objectName: "cropBox"
        visible: vc.inCrop
        anchors.fill: parent
        onVisibleChanged: if (cropBox.visible) ((cropRows.currentItem as CropRowSlot)?.rowItem ?? (cropRows.itemAtIndex(0) as CropRowSlot)?.rowItem)?.forceActiveFocus()
        ListView {
            id: cropRows
            objectName: "cropRows"
            x: vc.margin
            y: 330 * vc.unit
            width: 700 * vc.unit
            height: 350 * vc.unit
            orientation: ListView.Vertical
            spacing: 10 * vc.unit
            interactive: false
            keyNavigationEnabled: false
            boundsBehavior: Flickable.StopAtBounds
            model: vc.inCrop ? Page.boardRows : null
            delegate: CropRowSlot {}
        }
        Item {
            id: cropPreview
            objectName: "cropPreview"
            x: 920 * vc.unit
            y: 268 * vc.unit
            width: 904 * vc.unit
            height: 678 * vc.unit
            Rectangle {
                objectName: "cropFrame"
                anchors.fill: parent
                radius: 18 * vc.unit
                color: own.cropFrame
            }
            RoundPicture {
                objectName: "cropPicture"
                anchors.fill: parent
                visible: Page.cropPicture.length > 0
                source: Page.cropPicture
                radius: 18 * vc.unit
                crop: true
                pixelScale: vc.pixelScale
            }
            Item {
                objectName: "cropShadeTop"
                visible: Page.cropTop > 0
                x: 0
                y: 0
                width: parent.width
                height: parent.height * Page.cropTop
                clip: true
                Rectangle {
                    width: parent.width
                    height: Math.max(parent.height + 18 * vc.unit, 36 * vc.unit)
                    radius: 18 * vc.unit
                    color: own.cropShade
                }
            }
            Rectangle {
                objectName: "cropLineTop"
                visible: Page.cropTop > 0
                x: 0
                y: parent.height * Page.cropTop
                width: parent.width
                height: 2 * vc.unit
                color: Page.cropEdge === 2 ? Tokens.accent : own.cropLineDim
            }
            Item {
                objectName: "cropShadeBottom"
                visible: Page.cropBottom > 0
                x: 0
                y: parent.height - height
                width: parent.width
                height: parent.height * Page.cropBottom
                clip: true
                Rectangle {
                    y: parent.height - height
                    width: parent.width
                    height: Math.max(parent.height + 18 * vc.unit, 36 * vc.unit)
                    radius: 18 * vc.unit
                    color: own.cropShade
                }
            }
            Rectangle {
                objectName: "cropLineBottom"
                visible: Page.cropBottom > 0
                x: 0
                y: parent.height - parent.height * Page.cropBottom - height
                width: parent.width
                height: 2 * vc.unit
                color: Page.cropEdge === 3 ? Tokens.accent : own.cropLineDim
            }
            Item {
                objectName: "cropShadeLeft"
                visible: Page.cropLeft > 0
                x: 0
                y: 0
                width: parent.width * Page.cropLeft
                height: parent.height
                clip: true
                Rectangle {
                    width: Math.max(parent.width + 18 * vc.unit, 36 * vc.unit)
                    height: parent.height
                    radius: 18 * vc.unit
                    color: own.cropShade
                }
            }
            Rectangle {
                objectName: "cropLineLeft"
                visible: Page.cropLeft > 0
                x: parent.width * Page.cropLeft
                y: 0
                width: 2 * vc.unit
                height: parent.height
                color: Page.cropEdge === 0 ? Tokens.accent : own.cropLineDim
            }
            Item {
                objectName: "cropShadeRight"
                visible: Page.cropRight > 0
                x: parent.width - width
                y: 0
                width: parent.width * Page.cropRight
                height: parent.height
                clip: true
                Rectangle {
                    x: parent.width - width
                    width: Math.max(parent.width + 18 * vc.unit, 36 * vc.unit)
                    height: parent.height
                    radius: 18 * vc.unit
                    color: own.cropShade
                }
            }
            Rectangle {
                objectName: "cropLineRight"
                visible: Page.cropRight > 0
                x: parent.width - parent.width * Page.cropRight - width
                y: 0
                width: 2 * vc.unit
                height: parent.height
                color: Page.cropEdge === 1 ? Tokens.accent : own.cropLineDim
            }
            Rectangle {
                objectName: "cropBorder"
                anchors.fill: parent
                radius: 18 * vc.unit
                color: "transparent"
                border.width: vc.unit
                border.color: ink.plateEdge
            }
        }
        Line {
            objectName: "cropCaption"
            unit: vc.unit
            x: 920 * vc.unit
            y: 966 * vc.unit
            width: 904 * vc.unit
            boardLine: true
            text: Page.rowSentence
            color: Tokens.muted
            size: 20
            weight: Font.Normal
            elide: Text.ElideRight
        }
    }

    // One row of This game's crop (EclipseGameCrop:44-54, R-20261116-33).
    component CropRowSlot: FocusScope {
        id: cropSlot
        required property int index
        required property string key
        required property string label
        required property string value
        required property bool steps
        required property bool opens
        required property bool isSwitch
        required property bool switchOn
        required property int row
        readonly property Item rowItem: cropRow
        width: cropRows.width
        height: cropRow.height
        Component.onCompleted: if (cropSlot.index === Math.min(Math.max(Page.focusedContent, 0), 4) && cropBox.visible && !cropRows.activeFocus) { cropRows.currentIndex = cropSlot.index; cropRow.forceActiveFocus() }
        PageRow {
            id: cropRow
            focus: true
            unit: vc.unit
            controller: vc.controller
            pixelScale: vc.pixelScale
            width: parent.width
            index: cropSlot.index
            label: cropSlot.label
            value: cropSlot.value
            steps: cropSlot.steps
            opens: cropSlot.opens
            isSwitch: cropSlot.isSwitch
            switchOn: cropSlot.switchOn
            onActivated: Actions.pageChoose(cropSlot.row)
            onStepped: (by) => {
                cropRow.forceActiveFocus()
                Actions.pageStep(cropSlot.row, by)
            }
            onActiveFocusChanged: {
                if (!cropRow.activeFocus)
                    return
                cropRows.currentIndex = cropSlot.index
                cropRows.positionViewAtIndex(cropSlot.index, ListView.Contain)
                Actions.pageFocus(-1, cropSlot.row)
            }
            Keys.onUpPressed: (event) => {
                if (cropSlot.index > 0) {
                    cropRows.positionViewAtIndex(cropSlot.index - 1, ListView.Contain)
                    cropRows.currentIndex = cropSlot.index - 1
                    const prev = (cropRows.currentItem as CropRowSlot)?.rowItem
                    prev?.forceActiveFocus(Qt.TabFocusReason)
                } else {
                    vc.focusTrail()
                }
                event.accepted = true
            }
            Keys.onDownPressed: (event) => {
                if (cropSlot.index + 1 < cropRows.count) {
                    cropRows.positionViewAtIndex(cropSlot.index + 1, ListView.Contain)
                    cropRows.currentIndex = cropSlot.index + 1
                    const next = (cropRows.currentItem as CropRowSlot)?.rowItem
                    next?.forceActiveFocus(Qt.TabFocusReason)
                }
                event.accepted = true
            }
            Keys.onLeftPressed: (event) => {
                Actions.pageStep(cropSlot.row, -1)
                event.accepted = true
            }
            Keys.onRightPressed: (event) => {
                Actions.pageStep(cropSlot.row, 1)
                event.accepted = true
            }
        }
    }
}
