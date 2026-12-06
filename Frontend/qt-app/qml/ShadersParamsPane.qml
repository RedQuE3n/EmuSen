pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.App

// Right Shaders bottom pane: inline parameter search, reset, and dynamic parameter controls.
Item {
    id: paramsWrap
    required property var host
    required property var slidersModel

    Item {
        id: asideArea
        objectName: "shadersAside"
        x: paramsWrap.host.asideX
        y: 196 * paramsWrap.host.px + paramsWrap.host.previewHeight
        width: paramsWrap.host.asideWidth
        height: 1090 * paramsWrap.host.px - asideArea.y
        readonly property var host: paramsWrap.host
        readonly property var slidersModel: paramsWrap.slidersModel

    Item {
        id: paramToolbar
        objectName: "paramToolbar"
        x: 0
        y: 0
        width: asideArea.width
        height: 44 * asideArea.host.px
        Rectangle {
            id: paramSearchBox
            objectName: "paramSearchBar"
            readonly property bool isFocused: asideArea.host.settings.shadersFocusZone === 5 && asideArea.host.paramBtnIdx === 0
            x: 0
            y: 0
            width: 450 * asideArea.host.px
            height: 44 * asideArea.host.px
            radius: 22 * asideArea.host.px
            color: Kit.Tokens.inputSurface
            border.width: 1 * asideArea.host.px
            border.color: paramSearchBox.isFocused ? Kit.Tokens.accent : ThemeInk.hairline
            Kit.FocusRing {
                objectName: "paramSearchRing"
                visible: paramSearchBox.isFocused
                anchors.fill: parent
                radius: 22 * asideArea.host.px
                gap: 2 * asideArea.host.px
                thickness: 2 * asideArea.host.px
                glowColor: Kit.Tokens.glowColor
                glowBlur: 24 * asideArea.host.px
                glowSpread: 4 * asideArea.host.px
                pixelScale: asideArea.host.pixelScale
            }
            CardLine {
                objectName: "paramSearchWords"
                x: 18 * asideArea.host.px
                y: (paramSearchBox.height - height) / 2
                width: paramSearchBox.width - 36 * asideArea.host.px
                unit: asideArea.host.px
                boardLine: true
                size: 16
                weight: Font.Normal
                color: (asideArea.host.paramsMeta?.hasSearch === true) ? Kit.Tokens.text : Kit.Tokens.muted
                elide: Text.ElideRight
                text: asideArea.host.labels?.paramSearchPlaceholder ?? ""
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: asideArea.host.settings.shadersSearchParams()
            }
        }
        Rectangle {
            id: modPill
            objectName: "paramModifiedPill"
            x: 464 * asideArea.host.px
            y: 4 * asideArea.host.px
            width: modWord.width + 24 * asideArea.host.px
            height: 36 * asideArea.host.px
            radius: 18 * asideArea.host.px
            color: (asideArea.host.paramsMeta?.modified ?? 0) > 0 ? ThemeInk.attentionFill : Kit.Tokens.inputSurface
            border.width: 1 * asideArea.host.px
            border.color: (asideArea.host.paramsMeta?.modified ?? 0) > 0 ? Kit.Tokens.coronaColor : ThemeInk.hairline
            CardLine {
                id: modWord
                anchors.centerIn: parent
                unit: asideArea.host.px
                boardLine: true
                size: 14
                weight: Font.DemiBold
                color: (asideArea.host.paramsMeta?.modified ?? 0) > 0 ? Kit.Tokens.coronaColor : Kit.Tokens.muted
                text: asideArea.host.labels?.paramModified ?? ""
            }
        }
        Rectangle {
            id: paramResetBox
            objectName: "paramResetButton"
            readonly property bool isFocused: asideArea.host.settings.shadersFocusZone === 5 && asideArea.host.paramBtnIdx === 1
            x: asideArea.width - width
            y: 0
            width: paramResetWord.width + 32 * asideArea.host.px
            height: 44 * asideArea.host.px
            radius: 22 * asideArea.host.px
            color: Kit.Tokens.surfaceRaised
            border.width: 1.5 * asideArea.host.px
            border.color: paramResetBox.isFocused ? Kit.Tokens.accent : ThemeInk.pillBorder
            Kit.FocusRing {
                objectName: "paramResetRing"
                visible: paramResetBox.isFocused
                anchors.fill: parent
                radius: 22 * asideArea.host.px
                gap: 2 * asideArea.host.px
                thickness: 2 * asideArea.host.px
                glowColor: Kit.Tokens.glowColor
                glowBlur: 24 * asideArea.host.px
                glowSpread: 4 * asideArea.host.px
                pixelScale: asideArea.host.pixelScale
            }
            CardLine {
                id: paramResetWord
                objectName: "paramResetLabel"
                x: 16 * asideArea.host.px
                y: (paramResetBox.height - paramResetWord.height) / 2
                unit: asideArea.host.px
                boardLine: true
                size: 15
                weight: Font.DemiBold
                color: Kit.Tokens.text
                text: asideArea.host.labels?.paramReset ?? ""
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: asideArea.host.settings.shadersResetParams()
            }
        }
    }

    Kit.EdgeFade {
        x: 0
        y: 56 * asideArea.host.px
        width: asideArea.width
        height: asideArea.height - 56 * asideArea.host.px
        length: 28 * asideArea.host.px
        pixelScale: asideArea.host.pixelScale
        fadeTop: !slidersList.atYBeginning
        fadeBottom: !slidersList.atYEnd
        ListView {
            id: slidersList
            objectName: "slidersRow"
            anchors.fill: parent
            visible: asideArea.slidersModel.count > 0
            spacing: 8 * asideArea.host.px
            clip: true
            reuseItems: true
            boundsBehavior: Flickable.StopAtBounds
            readonly property int targetFocusIdx: asideArea.host.settings.shadersFocusZone === 6 ? asideArea.host.settings.shadersFocusedSlider : -1
            model: asideArea.slidersModel
            Binding {
                target: slidersList
                property: "currentIndex"
                value: slidersList.targetFocusIdx
            }
            onCurrentIndexChanged: if (slidersList.currentIndex >= 0) slidersList.positionViewAtIndex(slidersList.currentIndex, ListView.Contain)
            delegate: Item {
                id: slCol
                required property int index
                required property var model
                readonly property var itemData: slCol.model.item
                readonly property bool isHeading: slCol.itemData.isHeading === true
                readonly property bool isSlider: slCol.itemData.isSlider === true
                readonly property bool isChoice: slCol.itemData.isChoice === true
                readonly property bool isSwitch: slCol.itemData.isSwitch === true
                readonly property int itemSlot: slCol.itemData.slot ?? slCol.index
                readonly property bool isFocused: !slCol.isHeading && asideArea.host.settings.shadersFocusZone === 6 && asideArea.host.settings.shadersFocusedSlider === slCol.itemSlot
                readonly property real fillNorm: slCol.itemData.ratio ?? 0
                objectName: slCol.itemData.boxName ?? ""
                width: slidersList.width
                height: slCol.isHeading ? 28 * asideArea.host.px : (slCol.isSlider ? 54 * asideArea.host.px : 46 * asideArea.host.px)
                CardLine {
                    visible: slCol.isHeading
                    x: 4 * asideArea.host.px
                    y: 6 * asideArea.host.px
                    width: slCol.width - 8 * asideArea.host.px
                    unit: asideArea.host.px
                    boardLine: true
                    size: 12
                    weight: Font.Bold
                    spacing: 1.4
                    capitalization: Font.AllUppercase
                    color: Kit.Tokens.coronaColor
                    text: slCol.itemData.label ?? ""
                }
                Kit.FocusRing {
                    objectName: slCol.itemData.ringName ?? ""
                    visible: slCol.isFocused
                    anchors.fill: slBox
                    radius: 12 * asideArea.host.px
                    gap: 2 * asideArea.host.px
                    thickness: 2 * asideArea.host.px
                    glowColor: Kit.Tokens.glowColor
                    glowBlur: 24 * asideArea.host.px
                    glowSpread: 5 * asideArea.host.px
                    pixelScale: asideArea.host.pixelScale
                }
                Rectangle {
                    id: slBox
                    visible: !slCol.isHeading
                    anchors.fill: parent
                    radius: 12 * asideArea.host.px
                    color: slCol.isFocused ? Kit.Tokens.surfaceRaised : Kit.Tokens.inputSurface
                    border.width: 1 * asideArea.host.px
                    border.color: ThemeInk.hairline
                }
                CardLine {
                    id: slLabel
                    visible: !slCol.isHeading
                    objectName: slCol.itemData.labelName ?? ""
                    x: 16 * asideArea.host.px
                    y: slCol.isSlider ? 6 * asideArea.host.px : (slCol.height - slLabel.height) / 2
                    width: slCol.isSlider ? (slCol.width - slVal.width - 42 * asideArea.host.px) : (slCol.width - 260 * asideArea.host.px)
                    unit: asideArea.host.px
                    boardLine: true
                    size: 16
                    weight: Font.DemiBold
                    color: Kit.Tokens.text
                    elide: Text.ElideRight
                    text: slCol.itemData.displayLabel ?? slCol.itemData.label ?? ""
                }
                CardLine {
                    id: slVal
                    objectName: slCol.itemData.valName ?? ""
                    visible: !slCol.isHeading && !slCol.isChoice
                    x: slCol.isSlider ? (slCol.width - slVal.width - 16 * asideArea.host.px) : (slCol.width - slVal.width - 68 * asideArea.host.px)
                    y: slCol.isSlider ? 6 * asideArea.host.px : (slCol.height - slVal.height) / 2
                    unit: asideArea.host.px
                    boardLine: true
                    size: 15
                    weight: Font.Normal
                    family: Kit.Tokens.faceCode
                    color: slCol.itemData.modified === true ? Kit.Tokens.coronaColor : ThemeInk.body
                    text: slCol.itemData.value ?? ""
                }
                Row {
                    visible: !slCol.isHeading && slCol.isChoice
                    anchors.right: parent.right
                    anchors.rightMargin: 16 * asideArea.host.px
                    y: (slCol.height - height) / 2
                    spacing: 12 * asideArea.host.px
                    CardLine {
                        unit: asideArea.host.px
                        boardLine: true
                        size: 15
                        weight: Font.DemiBold
                        color: Kit.Tokens.accent
                        text: asideArea.host.labels?.stepLeft ?? ""
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: asideArea.host.settings.shadersStepSlider(slCol.itemSlot, -1)
                        }
                    }
                    CardLine {
                        unit: asideArea.host.px
                        boardLine: true
                        size: 15
                        weight: Font.DemiBold
                        color: slCol.itemData.modified === true ? Kit.Tokens.coronaColor : Kit.Tokens.text
                        text: slCol.itemData.value ?? ""
                    }
                    CardLine {
                        unit: asideArea.host.px
                        boardLine: true
                        size: 15
                        weight: Font.DemiBold
                        color: Kit.Tokens.accent
                        text: asideArea.host.labels?.stepRight ?? ""
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: asideArea.host.settings.shadersStepSlider(slCol.itemSlot, 1)
                        }
                    }
                }
                Rectangle {
                    id: slTrack
                    visible: !slCol.isHeading && slCol.isSlider
                    x: 16 * asideArea.host.px
                    y: 34 * asideArea.host.px
                    width: slCol.width - 32 * asideArea.host.px
                    height: 6 * asideArea.host.px
                    radius: 3 * asideArea.host.px
                    color: ThemeInk.track
                    Rectangle {
                        x: 0
                        y: 0
                        width: slTrack.width * slCol.fillNorm
                        height: slTrack.height
                        radius: 3 * asideArea.host.px
                        color: Kit.Tokens.accent
                    }
                    Rectangle {
                        objectName: slCol.itemData.knobName ?? ""
                        x: slTrack.width * slCol.fillNorm - 9 * asideArea.host.px
                        y: -6 * asideArea.host.px
                        width: 18 * asideArea.host.px
                        height: 18 * asideArea.host.px
                        radius: 9 * asideArea.host.px
                        color: Kit.Tokens.surface
                        border.width: 2.5 * asideArea.host.px
                        border.color: Kit.Tokens.accent
                    }
                }
                Rectangle {
                    visible: !slCol.isHeading && slCol.isSwitch
                    x: slCol.width - 56 * asideArea.host.px
                    y: (slCol.height - height) / 2
                    width: 40 * asideArea.host.px
                    height: 22 * asideArea.host.px
                    radius: 11 * asideArea.host.px
                    color: slCol.itemData.on === true ? Kit.Tokens.accent : ThemeInk.track
                    Rectangle {
                        x: slCol.itemData.on === true ? 20 * asideArea.host.px : 2 * asideArea.host.px
                        y: 2 * asideArea.host.px
                        width: 18 * asideArea.host.px
                        height: 18 * asideArea.host.px
                        radius: 9 * asideArea.host.px
                        color: Kit.Tokens.overAccent
                    }
                }
                MouseArea {
                    id: sliderMouse
                    visible: !slCol.isHeading && !slCol.isChoice
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onPressed: (mouse) => {
                        if (slCol.isSlider) asideArea.host.settings.shadersSlideSlider(slCol.itemSlot, (mouse.x - 16 * asideArea.host.px) / slTrack.width)
                        else asideArea.host.settings.shadersStepSlider(slCol.itemSlot, 1)
                    }
                    onPositionChanged: (mouse) => {
                        if (sliderMouse.pressed && slCol.isSlider) asideArea.host.settings.shadersSlideSlider(slCol.itemSlot, (mouse.x - 16 * asideArea.host.px) / slTrack.width)
                    }
                }
            }
            footer: Item {
                width: slidersList.width
                height: asideArea.host.model?.allSettings?.visible === true ? 54 * asideArea.host.px : 0
                Rectangle {
                    id: allParamsBtn
                    objectName: "allParamsButton"
                    visible: asideArea.host.model?.allSettings?.visible === true
                    readonly property bool isFocused: asideArea.host.settings.shadersFocusZone === 7
                    x: 0
                    y: 10 * asideArea.host.px
                    width: parent.width
                    height: 42 * asideArea.host.px
                    radius: 12 * asideArea.host.px
                    color: allParamsBtn.isFocused ? Kit.Tokens.accent : Kit.Tokens.surfaceRaised
                    border.width: 1 * asideArea.host.px
                    border.color: allParamsBtn.isFocused ? Kit.Tokens.accent : ThemeInk.pillBorder
                    Kit.FocusRing {
                        objectName: "allParamsRing"
                        visible: allParamsBtn.isFocused
                        anchors.fill: parent
                        radius: 12 * asideArea.host.px
                        gap: 2 * asideArea.host.px
                        thickness: 2 * asideArea.host.px
                        glowColor: Kit.Tokens.glowColor
                        glowBlur: 24 * asideArea.host.px
                        glowSpread: 4 * asideArea.host.px
                        pixelScale: asideArea.host.pixelScale
                    }
                    CardLine {
                        objectName: "allParamsLabel"
                        anchors.centerIn: parent
                        unit: asideArea.host.px
                        boardLine: true
                        size: 15
                        weight: Font.DemiBold
                        color: allParamsBtn.isFocused ? Kit.Tokens.overAccent : Kit.Tokens.coronaColor
                        text: asideArea.host.model?.allSettings?.text ?? ""
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: {
                            asideArea.host.settings.shadersCategory(1000)
                            asideArea.host.settings.shadersKeyNav(4)
                        }
                    }
                }
            }
        }
    }

    CardLine {
        objectName: "paramsEmptyText"
        visible: asideArea.slidersModel.count === 0
        x: 0
        y: 72 * asideArea.host.px
        width: asideArea.width
        unit: asideArea.host.px
        boardLine: true
        size: 16
        weight: Font.Normal
        color: Kit.Tokens.muted
        wrapMode: Text.WordWrap
        text: asideArea.host.paramsMeta?.emptyText ?? ""
    }
    }
}
