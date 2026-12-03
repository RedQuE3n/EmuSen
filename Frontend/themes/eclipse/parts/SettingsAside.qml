pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Theme

// The About panel beside the rows, as the boards draw it: the preview and its caption, the focused row's name, the program's sentence, further and muted lines, and chips, 22 apart (G:138-151; EmuSen_Qt.md §3.4.11).
FocusScope {
    id: root
    // A board pixel in canvas units, Board.unit.
    required property real unit
    required property var controller
    // The focused row's name, the panel's heading (G:162).
    property string heading
    // Scene pixels to a canvas unit, so the picture's glows blur at the pixels drawn.
    property real pixelScale: 1
    // The focused row's short line, drawn under the folder count card (G:30).
    property string focusedAbout
    // Settings.preview's numbers, the theme API's (EmuSen_Qt.md §3.2): 1 picture, 2 meter, 3 variants, 4 text sizes, 6 face buttons, 7 folder count, 8 eclipse mark, 9 scraping chips.
    readonly property bool pictured: Settings.preview === 1
    readonly property bool variantsPicker: Settings.preview === 3
    readonly property bool sampled: Settings.preview === 4
    readonly property bool marked: Settings.preview === 8
    readonly property bool isConsoles: Settings.consolesSubtitle.length > 0
    readonly property bool isSound: !root.isConsoles && !root.variantsPicker && Settings.inlinePills.length === 1
    readonly property bool isTools: !root.isConsoles && !root.variantsPicker && Settings.boardTrailLine.length === 0 && Settings.inlinePills.length > 1
    objectName: "settingsAside"
    width: 424 * root.unit
    height: column.height
    Ink {
        id: ink
    }
    SettingsInk {
        id: own
    }
    Column {
        id: column
        width: root.width
        spacing: 22 * root.unit
    // The picture, 318 high at a corner of 22 inside its 2 px rim and its 60 px glow (G:146): the paused game's own frame, none while no game is paused (R-20261116-25).
    Item {
        id: picture
        objectName: "asidePicture"
        visible: root.pictured && Session.frame !== null
        width: root.width
        height: 318 * root.unit
        readonly property real radius: 22 * root.unit
        Glow {
            objectName: "asidePictureGlow"
            anchors.fill: parent
            radius: picture.radius
            color: own.pictureGlow
            blur: 60 * root.unit
            spread: 10 * root.unit
            pixelScale: root.pixelScale
        }
        Glow {
            objectName: "asidePictureRim"
            anchors.fill: parent
            radius: picture.radius
            color: ink.resumeRim
            spread: 2 * root.unit
            pixelScale: root.pixelScale
        }
        ShaderEffectSource {
            id: frame
            readonly property Item shown: Session.frame
            readonly property real cutWidth: frame.shown ? Math.min(frame.shown.width, frame.shown.height * picture.width / picture.height) : 0
            readonly property real cutHeight: frame.cutWidth * picture.height / picture.width
            sourceItem: picture.visible ? frame.shown : null
            hideSource: false
            visible: false
            sourceRect: frame.shown ? Qt.rect((frame.shown.width - frame.cutWidth) / 2, (frame.shown.height - frame.cutHeight) / 2, frame.cutWidth, frame.cutHeight) : Qt.rect(0, 0, 0, 0)
            textureSize: Qt.size(Math.ceil(picture.width * root.pixelScale), Math.ceil(picture.height * root.pixelScale))
        }
        Shape {
            objectName: "asidePictureFrame"
            anchors.fill: parent
            visible: Session.frame !== null
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                strokeColor: "transparent"
                fillColor: "transparent"
                fillItem: frame
                fillTransform: PlanarTransform.fromScale(picture.width / Math.max(1, frame.textureSize.width), picture.height / Math.max(1, frame.textureSize.height))
                PathRectangle {
                    width: picture.width
                    height: picture.height
                    radius: picture.radius
                }
            }
        }
    }
    // The focused row's value words, which the ring shows inside it.
    Item {
        visible: false
        Repeater {
            model: Settings.rows
            delegate: Item {
                id: shown
                required property int index
                required property string value
                required property string about
                Binding {
                    target: meter
                    property: "value"
                    value: shown.value
                    when: shown.index === Settings.focused
                    restoreMode: Binding.RestoreNone
                }
                Binding {
                    target: root
                    property: "focusedAbout"
                    value: shown.about
                    when: shown.index === Settings.focused
                    restoreMode: Binding.RestoreNone
                }
            }
        }
    }
    SettingsMeter {
        id: meter
        unit: root.unit
        pixelScale: root.pixelScale
        visible: Settings.preview === 2
        share: Settings.meter
        caption: Settings.caption
    }
    SettingsFaces {
        unit: root.unit
        visible: Settings.preview === 6
    }
    SettingsFolder {
        unit: root.unit
        visible: Settings.preview === 7
        countText: Settings.samples[0] ?? ""
        underText: Settings.samples[1] ?? ""
        pathText: Settings.samples[2] ?? ""
    }
    SettingsMark {
        unit: root.unit
        pixelScale: root.pixelScale
        visible: root.marked
    }
    SettingsConsoleCard {
        unit: root.unit
        pixelScale: root.pixelScale
        visible: Settings.cardPlanet >= -2
    }
    SettingsThemePreview {
        unit: root.unit
        pixelScale: root.pixelScale
        visible: Settings.themePreview
    }
    Line {
        objectName: "asideCaption"
        unit: root.unit
        visible: picture.visible && text.length > 0
        width: root.width
        text: Settings.caption
        color: Tokens.muted
        wrapMode: Text.WordWrap
        lineHeightMode: Text.FixedHeight
        lineHeight: 1.5 * 18
        size: 18
    }
    // 3-column Night / Dawn / Dusk visual swatch picker cards for Display -> Appearance.
    Row {
        id: appearanceSwatches
        objectName: "appearanceSwatches"
        visible: root.variantsPicker
        width: root.width
        spacing: 10 * root.unit
        Repeater {
            model: root.variantsPicker ? Settings.inlinePills : []
            delegate: Rectangle {
                id: swatchCard
                required property int index
                required property string modelData
                readonly property bool selected: swatchCard.index === Settings.inlinePill
                objectName: "appearanceSwatch." + swatchCard.index
                width: (root.width - 20 * root.unit) / 3
                height: 104 * root.unit
                radius: 16 * root.unit
                border.width: swatchCard.selected ? 3 * root.unit : 1 * root.unit
                border.color: swatchCard.selected ? Tokens.accent : own.facesLine
                gradient: Gradient {
                    GradientStop { position: 0.0; color: swatchCard.index === 0 ? own.nightTop : (swatchCard.index === 1 ? own.dawnTop : own.duskTop) }
                    GradientStop { position: 0.65; color: swatchCard.index === 0 ? own.nightMid : (swatchCard.index === 1 ? own.dawnMid : own.duskMid) }
                    GradientStop { position: 1.0; color: swatchCard.index === 0 ? own.nightBot : (swatchCard.index === 1 ? own.dawnBot : own.duskBot) }
                }
                Column {
                    anchors.centerIn: parent
                    width: parent.width - 16 * root.unit
                    spacing: 8 * root.unit
                    Rectangle {
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: 18 * root.unit
                        height: 18 * root.unit
                        radius: 9 * root.unit
                        color: swatchCard.selected ? Tokens.accent : (swatchCard.index === 0 ? own.nightFg : (swatchCard.index === 1 ? own.dawnFg : own.duskFg))
                        opacity: swatchCard.selected ? 1.0 : 0.72
                    }
                    Line {
                        objectName: "asideSample." + swatchCard.index
                        unit: root.unit
                        width: parent.width
                        horizontalAlignment: Text.AlignHCenter
                        text: swatchCard.modelData
                        color: swatchCard.index === 0 ? own.nightFg : (swatchCard.index === 1 ? own.dawnFg : own.duskFg)
                        size: 19
                        weight: Tokens.weightTitle
                    }
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: Actions.settingsInlinePill(swatchCard.index)
                }
            }
        }
    }
    // The program's text-size samples, each a line scaled by its type scale.
    Repeater {
        model: root.sampled ? Settings.samples : []
        delegate: Line {
            required property int index
            required property string modelData
            objectName: "asideSample." + index
            unit: root.unit
            width: root.width
            text: modelData
            color: ink.emptyAbout
            wrapMode: Text.WordWrap
            lineHeightMode: Text.FixedHeight
            lineHeight: 1.5 * size
            size: 20 * (Settings.preview === 4 ? (Settings.sampleScales[index] ?? 1) : 1)
            weight: Tokens.weightSentence
        }
    }
    Line {
        objectName: "asideHeading"
        unit: root.unit
        visible: text.length > 0
        width: root.width
        text: root.heading
        color: Tokens.text
        wrapMode: Text.WordWrap
        size: 26
        weight: Tokens.weightTitle
    }
    SettingsFirmwareCard {
        unit: root.unit
        visible: Settings.firmwareCount > 0
    }
    // Theme metadata line drawn between heading and findings on Themes (EclipseSettingsThemes:73).
    Line {
        objectName: "asideMeta"
        unit: root.unit
        visible: !root.isConsoles && !root.isTools && Settings.cardPlanet < -2 && text.length > 0
        width: root.width
        text: Settings.boardMeta
        color: Tokens.muted
        wrapMode: Text.WordWrap
        lineHeightMode: Text.FixedHeight
        lineHeight: 1.5 * 18
        size: 18
    }
    Line {
        objectName: "asideSentence"
        unit: root.unit
        visible: text.length > 0
        width: root.width
        text: Settings.preview === 7 ? root.focusedAbout : Settings.boardSentence
        color: ink.emptyAbout
        wrapMode: Text.WordWrap
        lineHeightMode: Text.FixedHeight
        lineHeight: 1.5 * 20
        size: 20
        weight: Tokens.weightSentence
    }
    Repeater {
        model: Settings.firmwareCount > 0 ? [] : Settings.boardLines
        delegate: Line {
            required property int index
            required property string modelData
            objectName: "asideLine." + index
            unit: root.unit
            width: root.width
            text: modelData
            color: root.marked ? Tokens.accent : ink.emptyAbout
            family: root.marked ? Tokens.faceCode : Tokens.faceText
            boardLine: root.marked
            wrapMode: Text.WordWrap
            lineHeightMode: root.marked ? Text.ProportionalHeight : Text.FixedHeight
            lineHeight: root.marked ? 1 : 1.5 * 20
            size: 20
            weight: root.marked ? Font.Normal : Tokens.weightSentence
        }
    }
    Repeater {
        model: Settings.boardMuted
        delegate: Line {
            required property int index
            required property string modelData
            objectName: "asideMuted." + index
            unit: root.unit
            width: root.width
            text: modelData
            color: Tokens.muted
            wrapMode: Text.WordWrap
            lineHeightMode: Text.FixedHeight
            lineHeight: 1.5 * 18
            size: 18
        }
    }
    SettingsChips {
        unit: root.unit
        controller: root.controller
        pixelScale: root.pixelScale
        visible: Settings.preview === 9
        focus: Settings.preview === 9
    }
    // Sound Audio Pipeline trigger button.
    Rectangle {
        objectName: "soundTestCueBtn"
        visible: root.isSound && Settings.inlinePills.length > 0
        width: root.width
        height: 52 * root.unit
        radius: 26 * root.unit
        color: cueHover.hovered ? Tokens.accent : own.facesGround
        border.width: 2 * root.unit
        border.color: Tokens.accent
        HoverHandler {
            id: cueHover
            cursorShape: Qt.PointingHandCursor
        }
        Line {
            unit: root.unit
            anchors.centerIn: parent
            text: Settings.inlinePills.length > 0 ? Settings.inlinePills[0] : ""
            color: cueHover.hovered ? Tokens.overAccent : Tokens.text
            size: 18
            weight: Tokens.weightTitle
        }
        MouseArea {
            anchors.fill: parent
            onClicked: Actions.settingsInlinePill(0)
        }
    }
    // Consoles spec aside primary CTA.
    Rectangle {
        objectName: "consoleConfigureBtn"
        visible: root.isConsoles && Settings.boardMeta.length > 0
        width: root.width
        height: 52 * root.unit
        radius: 26 * root.unit
        color: Tokens.accent
        Line {
            unit: root.unit
            anchors.centerIn: parent
            text: Settings.boardMeta
            color: Tokens.overAccent
            size: 18
            weight: Tokens.weightTitle
        }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: Actions.settingsChoose(Settings.focused)
        }
    }
    // Console page Core Options button opening full-screen Eclipse Core Settings.
    Rectangle {
        objectName: "consoleCoreOptionsBtn"
        visible: !root.isConsoles && !root.isTools && Settings.cardPlanet >= -2 && Settings.boardMeta.length > 0
        width: root.width
        height: 50 * root.unit
        radius: 25 * root.unit
        color: coreOptsHover.hovered ? Tokens.accent : own.facesGround
        border.width: 2 * root.unit
        border.color: Tokens.accent
        HoverHandler {
            id: coreOptsHover
            cursorShape: Qt.PointingHandCursor
        }
        Line {
            unit: root.unit
            anchors.centerIn: parent
            text: Settings.boardMeta
            color: coreOptsHover.hovered ? Tokens.overAccent : Tokens.text
            size: 18
            weight: Tokens.weightTitle
        }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: Actions.settingsInlinePill(0)
        }
    }
    // Tools Hub Open CTA and Quick Actions.
    Column {
        objectName: "toolsQuickActions"
        visible: root.isTools
        width: root.width
        spacing: 12 * root.unit
        Rectangle {
            objectName: "toolsOpenFocusedBtn"
            visible: Settings.boardMeta.length > 0
            width: parent.width
            height: 52 * root.unit
            radius: 26 * root.unit
            color: Tokens.accent
            Line {
                unit: root.unit
                anchors.centerIn: parent
                text: Settings.boardMeta
                color: Tokens.overAccent
                size: 18
                weight: Tokens.weightTitle
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: Actions.settingsChoose(Settings.focused)
            }
        }
        Rectangle {
            width: parent.width
            height: 1 * root.unit
            color: own.facesLine
        }
        Line {
            unit: root.unit
            text: Settings.cardSubtitle
            color: Tokens.muted
            size: 14
            weight: Tokens.weightTitle
        }
        Repeater {
            model: root.isTools ? Settings.inlinePills : []
            delegate: Rectangle {
                id: qaBtn
                required property int index
                required property string modelData
                objectName: "toolsQuickAction." + qaBtn.index
                width: root.width
                height: 46 * root.unit
                radius: 23 * root.unit
                color: qaHover.hovered ? Tokens.surfaceRaised : own.facesGround
                border.width: 1 * root.unit
                border.color: qaHover.hovered ? Tokens.accent : own.facesLine
                HoverHandler {
                    id: qaHover
                    cursorShape: Qt.PointingHandCursor
                }
                Line {
                    unit: root.unit
                    anchors.centerIn: parent
                    text: qaBtn.modelData
                    color: Tokens.text
                    size: 17
                    weight: Tokens.weightTitle
                }
                MouseArea {
                    anchors.fill: parent
                    onClicked: Actions.settingsInlinePill(qaBtn.index)
                }
            }
        }
    }
    }
}
