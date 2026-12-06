pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.App

// Right Shaders top stage: console banner and live before/after split preview.
Item {
    id: stage
    required property var host

    // Active console & preset summary (x 994, y 130, w 830, h 40).
    Item {
        objectName: "shadersConsoleBanner"
        x: stage.host.asideX
        y: 130 * stage.host.px
        width: stage.host.asideWidth
        height: 40 * stage.host.px
        CardLine {
            id: headingLine
            objectName: "presetHeading"
            x: 0
            y: (parent.height - headingLine.height) / 2
            width: 390 * stage.host.px
            unit: stage.host.px
            boardLine: true
            size: 28
            weight: Font.DemiBold
            color: Kit.Tokens.text
            elide: Text.ElideRight
            text: stage.host.preview?.heading ?? ""
        }
        CardLine {
            id: subtitleLine
            objectName: "presetSubtitle"
            x: parent.width - subtitleLine.width
            y: (parent.height - subtitleLine.height) / 2
            width: parent.width - 400 * stage.host.px
            unit: stage.host.px
            boardLine: true
            size: 16
            weight: Font.Normal
            horizontalAlignment: Text.AlignRight
            color: ThemeInk.body
            elide: Text.ElideRight
            text: stage.host.preview?.consoleSummary ?? ""
        }
    }

    // Live Serenity Vulkan before/after split preview (x 994, y 180, 830x450).
    Item {
        id: previewBox
        objectName: "previewBox"
        x: stage.host.asideX
        y: 180 * stage.host.px
        width: stage.host.asideWidth
        height: stage.host.previewHeight
        Kit.Glow {
            objectName: "previewGlow"
            anchors.fill: parent
            radius: 20 * stage.host.px
            color: ThemeInk.glowWeak
            blur: 70 * stage.host.px
            spread: 12 * stage.host.px
            pixelScale: stage.host.pixelScale
        }
        Rectangle {
            objectName: "previewRim"
            x: -2 * stage.host.px
            y: -2 * stage.host.px
            width: previewBox.width + 4 * stage.host.px
            height: previewBox.height + 4 * stage.host.px
            radius: 22 * stage.host.px
            color: "transparent"
            border.width: 2 * stage.host.px
            border.color: ThemeInk.coronaSoft
        }
        Item {
            id: previewLayers
            objectName: "previewLayers"
            anchors.fill: parent
            Rectangle {
                anchors.fill: parent
                color: Kit.Tokens.surface
            }
            Image {
                id: unfilteredPic
                objectName: "previewUnfiltered"
                anchors.fill: parent
                source: stage.host.settings.shaderPreviewSource
                fillMode: Image.PreserveAspectCrop
                smooth: false
                cache: false
            }
            Item {
                id: filteredClip
                objectName: "previewFilteredClip"
                x: stage.host.splitPx
                y: 0
                width: Math.max(0, previewBox.width - stage.host.splitPx)
                height: previewBox.height
                clip: true
                visible: stage.host.hasFiltered && stage.host.settings.shaderPreviewFeed !== 0
                Kit.GamePicture {
                    id: filteredPic
                    objectName: "previewFiltered"
                    x: -stage.host.splitPx
                    y: 0
                    width: previewBox.width
                    height: previewBox.height
                    feed: stage.host.settings.shadersShown ? stage.host.settings.shaderPreviewFeed : 0
                    live: false
                }
            }
            Connections {
                target: stage.host.settings
                function onShaderPreviewReady() { filteredPic.update() }
            }
        }
        ShaderEffectSource {
            id: previewTex
            sourceItem: previewLayers
            hideSource: true
            live: true
            visible: false
            textureSize: Qt.size(Math.max(1, Math.ceil(previewBox.width)), Math.max(1, Math.ceil(previewBox.height)))
        }
        Shape {
            objectName: "previewClipped"
            anchors.fill: parent
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                strokeColor: "transparent"
                fillColor: "transparent"
                fillItem: previewTex
                fillTransform: PlanarTransform.fromScale(previewBox.width / Math.max(1, previewTex.textureSize.width), previewBox.height / Math.max(1, previewTex.textureSize.height))
                PathRectangle {
                    width: previewBox.width
                    height: previewBox.height
                    radius: 20 * stage.host.px
                }
            }
        }
        Rectangle {
            objectName: "previewDivider"
            x: stage.host.splitPx - 2 * stage.host.px
            y: 0
            width: 4 * stage.host.px
            height: previewBox.height
            color: Kit.Tokens.coronaColor
            Kit.Glow {
                anchors.fill: parent
                color: ThemeInk.coronaGlowMid
                blur: 22 * stage.host.px
                spread: 4 * stage.host.px
                pixelScale: stage.host.pixelScale
            }
        }
        Rectangle {
            objectName: "previewHandle"
            x: stage.host.splitPx - 30 * stage.host.px
            y: (previewBox.height - 60 * stage.host.px) / 2
            width: 60 * stage.host.px
            height: 60 * stage.host.px
            radius: 30 * stage.host.px
            color: Kit.Tokens.surface
            border.width: 2 * stage.host.px
            border.color: Kit.Tokens.coronaColor
            Kit.Glow {
                anchors.fill: parent
                radius: 30 * stage.host.px
                color: Kit.Tokens.coronaGlowColor
                blur: 26 * stage.host.px
                spread: 6 * stage.host.px
                pixelScale: stage.host.pixelScale
            }
            Shape {
                id: handleShape
                anchors.centerIn: parent
                readonly property real box: 24
                width: handleShape.box
                height: handleShape.box
                scale: (30 * stage.host.px) / handleShape.box
                transformOrigin: Item.Center
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    fillColor: "transparent"
                    strokeColor: Kit.Tokens.coronaColor
                    strokeWidth: 2
                    capStyle: ShapePath.RoundCap
                    joinStyle: ShapePath.RoundJoin
                    startX: 9; startY: 7
                    PathLine { x: 4; y: 12 }
                    PathLine { x: 9; y: 17 }
                    PathMove { x: 15; y: 7 }
                    PathLine { x: 20; y: 12 }
                    PathLine { x: 15; y: 17 }
                }
            }
        }
        Rectangle {
            id: beforeBadge
            objectName: "previewBeforePill"
            x: 16 * stage.host.px
            y: 16 * stage.host.px
            width: beforeWord.width + 28 * stage.host.px
            height: 38 * stage.host.px
            radius: 19 * stage.host.px
            color: ThemeInk.glassPill
            CardLine {
                id: beforeWord
                objectName: "previewBeforeWords"
                x: 14 * stage.host.px
                y: (beforeBadge.height - beforeWord.height) / 2
                unit: stage.host.px
                boardLine: true
                size: 17
                weight: Font.Normal
                color: Kit.Tokens.text
                text: stage.host.labels?.noFilter ?? ""
            }
        }
        Rectangle {
            id: afterBadge
            objectName: "previewAfterPill"
            x: previewBox.width - 16 * stage.host.px - afterBadge.width
            y: 16 * stage.host.px
            width: afterWord.width + 28 * stage.host.px
            height: 38 * stage.host.px
            radius: 19 * stage.host.px
            color: Kit.Tokens.accent
            CardLine {
                id: afterWord
                objectName: "previewAfterWords"
                x: 14 * stage.host.px
                y: (afterBadge.height - afterWord.height) / 2
                unit: stage.host.px
                boardLine: true
                size: 17
                weight: Font.DemiBold
                color: Kit.Tokens.overAccent
                text: (stage.host.settings.shadersComparing || !(stage.host.preview?.hasShader === true)) ? (stage.host.labels?.noFilter ?? "") : (stage.host.preview?.activeHeading ?? "")
            }
        }
        Rectangle {
            id: scrubBadge
            objectName: "previewScrubPill"
            visible: (stage.host.preview?.splitHint ?? "").length > 0
            x: previewBox.width - 16 * stage.host.px - scrubBadge.width
            y: previewBox.height - 16 * stage.host.px - scrubBadge.height
            width: scrubWords.width + 28 * stage.host.px
            height: 34 * stage.host.px
            radius: 17 * stage.host.px
            color: ThemeInk.glassPill
            border.width: 1 * stage.host.px
            border.color: ThemeInk.hairline
            CardLine {
                id: scrubWords
                objectName: "previewScrubWords"
                x: 14 * stage.host.px
                y: (scrubBadge.height - scrubWords.height) / 2
                unit: stage.host.px
                boardLine: true
                boardLineHeight: 18
                size: 14
                weight: Font.Normal
                color: Kit.Tokens.muted
                text: stage.host.preview?.splitHint ?? ""
            }
        }
        // GPU ms + SPIR-V Cached badge under the filter's name, clear of the split line.
        Rectangle {
            id: previewSpirvBadge
            objectName: "previewSpirvPill"
            x: previewBox.width - 16 * stage.host.px - previewSpirvBadge.width
            y: afterBadge.y + afterBadge.height + 8 * stage.host.px
            width: previewSpirvRow.implicitWidth + 24 * stage.host.px
            height: 34 * stage.host.px
            radius: 17 * stage.host.px
            color: ThemeInk.glassPill
            border.width: 1 * stage.host.px
            border.color: stage.host.preview?.spirvCached === true ? ThemeInk.success : ThemeInk.hairline
            Row {
                id: previewSpirvRow
                anchors.centerIn: parent
                spacing: 8 * stage.host.px
                CardLine {
                    anchors.verticalCenter: parent.verticalCenter
                    unit: stage.host.px
                    boardLine: true
                    size: 13
                    family: Kit.Tokens.faceCode
                    color: Kit.Tokens.text
                    text: stage.host.preview?.gpuCost ?? ""
                }
                CardLine {
                    anchors.verticalCenter: parent.verticalCenter
                    unit: stage.host.px
                    boardLine: true
                    size: 12
                    weight: Font.Bold
                    color: stage.host.preview?.spirvCached === true ? ThemeInk.success : Kit.Tokens.muted
                    text: stage.host.preview?.spirvLabel ?? ""
                }
            }
        }
        MouseArea {
            id: splitMouse
            anchors.fill: parent
            cursorShape: Qt.SplitHCursor
            onPressed: (mouse) => stage.host.settings.shadersSetSplit(mouse.x / previewBox.width)
            onPositionChanged: (mouse) => { if (splitMouse.pressed) stage.host.settings.shadersSetSplit(mouse.x / previewBox.width) }
        }
        // Interactive Compare Split % slider at bottom-left of preview stage.
        Rectangle {
            id: compareSplitBar
            objectName: "compareSplitSlider"
            x: 16 * stage.host.px
            y: previewBox.height - 16 * stage.host.px - height
            width: 392 * stage.host.px
            height: 36 * stage.host.px
            radius: 18 * stage.host.px
            color: ThemeInk.glassPill
            border.width: 1 * stage.host.px
            border.color: ThemeInk.hairline
            CardLine {
                id: splitLbl
                x: 14 * stage.host.px
                y: (compareSplitBar.height - splitLbl.height) / 2
                unit: stage.host.px
                boardLine: true
                size: 13
                weight: Font.DemiBold
                color: Kit.Tokens.text
                text: stage.host.labels?.compareSplit ?? ""
            }
            Rectangle {
                id: compareTrack
                x: splitLbl.x + splitLbl.width + 12 * stage.host.px
                y: (compareSplitBar.height - height) / 2
                width: compareSplitBar.width - x - 58 * stage.host.px
                height: 6 * stage.host.px
                radius: 3 * stage.host.px
                color: ThemeInk.track
                Rectangle {
                    width: compareTrack.width * Math.max(0, Math.min(1, stage.host.splitRatio))
                    height: compareTrack.height
                    radius: 3 * stage.host.px
                    color: Kit.Tokens.coronaColor
                }
                Rectangle {
                    x: compareTrack.width * Math.max(0, Math.min(1, stage.host.splitRatio)) - 7 * stage.host.px
                    y: -4 * stage.host.px
                    width: 14 * stage.host.px
                    height: 14 * stage.host.px
                    radius: 7 * stage.host.px
                    color: Kit.Tokens.surface
                    border.width: 2 * stage.host.px
                    border.color: Kit.Tokens.coronaColor
                }
            }
            CardLine {
                id: splitPctTxt
                objectName: "compareSplitPct"
                x: compareSplitBar.width - width - 14 * stage.host.px
                y: (compareSplitBar.height - splitPctTxt.height) / 2
                unit: stage.host.px
                boardLine: true
                size: 13
                weight: Font.Bold
                family: Kit.Tokens.faceCode
                color: Kit.Tokens.coronaColor
                text: Math.round(stage.host.splitRatio * 100) + (stage.host.preview.percentSign ?? "")
            }
            MouseArea {
                id: compareBarMouse
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onPressed: (mouse) => stage.host.settings.shadersSetSplit((mouse.x - compareTrack.x) / Math.max(1, compareTrack.width))
                onPositionChanged: (mouse) => { if (compareBarMouse.pressed) stage.host.settings.shadersSetSplit((mouse.x - compareTrack.x) / Math.max(1, compareTrack.width)) }
            }
        }
    }
}
