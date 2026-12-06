pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Effects
import QtQuick.Shapes
import EmuSen.Theme

// Hero stage for Eclipse 2.0 Home: eyebrow pill, Clear Logo marquee or display title, metadata + auto-save badge, blurb, and 16:9 video/still stage with overlapping 3D box art.
Item {
    id: hero
    objectName: "arrivalMain"
    required property real unit
    required property real pixelScale
    required property var currentTile
    required property bool resuming
    required property bool useShaderEffects
    required property bool previewMuted
    required property real encoreHanded
    required property real encoreMainOpacity
    required property real encoreMainX
    required property color heroTitleTint
    required property color eyebrowBg
    required property color eyebrowBorder
    required property color eyebrowInk
    required property real recentHeadingY
    signal toggleMuteRequested()

    Ink {
        id: ink
    }

    readonly property int heroStatesCount: hero.currentTile ? hero.currentTile.statesCount : 0
    readonly property bool heroHasResume: hero.resuming || hero.heroStatesCount > 0
    readonly property string heroTitle: hero.resuming ? Session.title : hero.currentTile?.title ?? (Library.consoles.count === 0 ? Words.addFolder : Words.noRecent)
    readonly property string heroConsoleName: hero.resuming ? Session.console : (hero.currentTile ? hero.currentTile.consoleName : "")
    readonly property string heroCoreName: hero.resuming ? (Session.engineName.length > 0 ? Session.engineName : (hero.currentTile ? hero.currentTile.engineName : "")) : (hero.currentTile ? hero.currentTile.engineName : "")
    readonly property bool heroCoreLibretro: hero.resuming ? (Session.engineName.length > 0 ? Session.libretro : (hero.currentTile ? hero.currentTile.libretro : false)) : (hero.currentTile ? hero.currentTile.libretro : false)
    readonly property bool heroIsRecent: hero.resuming || (hero.currentTile !== null && hero.currentTile.played)
    readonly property string heroMarquee: hero.currentTile ? hero.currentTile.marquee : ""
    readonly property bool showMarquee: hero.heroMarquee.length > 0 && heroMarqueeImg.status === Image.Ready
    readonly property string heroYearText: hero.currentTile && hero.currentTile.year > 0 ? hero.currentTile.year.toString() : ""
    readonly property string heroGenreText: hero.currentTile ? hero.currentTile.genre : ""
    readonly property string heroPlayersText: hero.currentTile ? hero.currentTile.playersWords : ""
    readonly property string heroPlayedText: hero.resuming ? Words.heroPlayed(Session.played) : (hero.currentTile ? hero.currentTile.heroPlayedWords : "")
    readonly property string heroMetaText: Words.line([hero.heroYearText, hero.heroGenreText, hero.heroPlayersText, hero.heroPlayedText])
    readonly property string heroDescription: hero.currentTile ? hero.currentTile.description : ""
    readonly property string heroBox3d: hero.currentTile ? hero.currentTile.box3d : ""
    readonly property string heroCover: hero.currentTile ? hero.currentTile.cover : ""
    readonly property string heroPicture: hero.currentTile ? (hero.currentTile.hero.length > 0 ? hero.currentTile.hero : (hero.currentTile.miximage.length > 0 ? hero.currentTile.miximage : hero.currentTile.cover)) : ""
    readonly property bool previewIsVideo: hero.resuming || (Library.playVideos && (Library.previewShowing || (hero.currentTile !== null && hero.currentTile.video.length > 0)))
    readonly property real heroLeftW: heroMedia.visible ? Math.max(460 * hero.unit, Math.min(900 * hero.unit, heroMedia.x - 136 * hero.unit)) : Math.min(980 * hero.unit, hero.width - 192 * hero.unit)
    readonly property color successInk: ink.isLight ? "#0F5132" : "#5CE0B8"
    readonly property color successDot: "#45C49E"
    readonly property color stillDot: "#F0B45A"
    readonly property color successBg: ink.isLight ? "#F2E8FAF2" : "#E00A221E"
    readonly property color successEdge: ink.isLight ? Qt.rgba(15 / 255, 81 / 255, 50 / 255, 0.42) : Qt.rgba(69 / 255, 196 / 255, 158 / 255, 0.48)

    anchors.fill: parent
    opacity: hero.encoreMainOpacity
    transform: Translate { x: hero.encoreMainX * hero.unit }

    Rectangle {
        id: eyebrowPill
        objectName: "eyebrowPill"
        x: 96 * hero.unit
        y: 150 * hero.unit
        visible: eyebrow.text.length > 0
        width: Math.min(hero.heroLeftW, eyebrowRow.implicitWidth + 28 * hero.unit)
        height: 34 * hero.unit
        radius: height / 2
        color: hero.eyebrowBg
        border.width: 1 * hero.unit
        border.color: hero.eyebrowBorder
        Row {
            id: eyebrowRow
            x: 14 * hero.unit
            anchors.verticalCenter: parent.verticalCenter
            spacing: 7 * hero.unit
            Rectangle {
                id: eyebrowDot
                anchors.verticalCenter: parent.verticalCenter
                width: 8 * hero.unit
                height: 8 * hero.unit
                radius: 4 * hero.unit
                color: hero.successDot
            }
            Line {
                id: eyebrow
                objectName: "eyebrow"
                unit: hero.unit
                anchors.verticalCenter: parent.verticalCenter
                width: Math.min(implicitWidth, Math.max(40 * hero.unit, hero.heroLeftW - 28 * hero.unit - eyebrowDot.width - eyebrowCoreSymbol.width - (eyebrowCoreSuffix.visible ? eyebrowCoreSuffix.implicitWidth : 0) - 28 * hero.unit))
                text: hero.currentTile !== null ? Words.line([hero.heroIsRecent ? Words.continuePlaying : Words.homeFeatured, hero.heroConsoleName, hero.heroCoreName]) : ""
                capitalization: Font.AllUppercase
                color: hero.eyebrowInk
                elide: Text.ElideRight
                size: 13.5
                weight: Font.DemiBold
                spacing: 0.08 * 13.5
            }
            CoreSymbol {
                id: eyebrowCoreSymbol
                objectName: "eyebrowCoreSymbol"
                anchors.verticalCenter: parent.verticalCenter
                visible: hero.heroCoreName.length > 0
                name: hero.heroCoreName
                libretro: hero.heroCoreLibretro
                side: 13.5
                unit: hero.unit
                fallbackInk: hero.eyebrowInk
                cut: ink.isLight ? "#FFF8F3" : "#11131C"
            }
            Line {
                id: eyebrowCoreSuffix
                objectName: "eyebrowCoreSuffix"
                unit: hero.unit
                anchors.verticalCenter: parent.verticalCenter
                visible: hero.heroCoreName.length > 0
                text: Words.homeCoreSuffix
                capitalization: Font.AllUppercase
                color: hero.eyebrowInk
                size: 13.5
                weight: Font.DemiBold
                spacing: 0.08 * 13.5
            }
        }
    }

    // Clear Logo marquee artwork or bounded 2-line display typography.
    Item {
        id: titleLine
        objectName: "titleLine"
        x: 96 * hero.unit
        y: eyebrowPill.y + eyebrowPill.height + 16 * hero.unit
        width: hero.heroLeftW
        height: hero.showMarquee ? 104 * hero.unit : Math.max(64 * hero.unit, title.lineCount * title.lineHeight * hero.unit)
    }
    Image {
        id: heroMarqueeImg
        objectName: "heroMarquee"
        x: titleLine.x
        y: titleLine.y
        width: Math.min(540 * hero.unit, titleLine.width)
        height: 104 * hero.unit
        visible: hero.showMarquee
        source: hero.heroMarquee
        fillMode: Image.PreserveAspectFit
        horizontalAlignment: Image.AlignLeft
        verticalAlignment: Image.AlignVCenter
        asynchronous: true
    }
    Line {
        id: title
        objectName: "title"
        unit: hero.unit
        x: titleLine.x
        y: titleLine.y + (titleLine.height - height) / 2
        width: titleLine.width
        visible: !hero.showMarquee
        text: hero.heroTitle
        color: hero.heroTitleTint
        wrapMode: Text.WordWrap
        maximumLineCount: 2
        elide: Text.ElideRight
        lineHeightMode: Text.FixedHeight
        lineHeight: 1.06 * 58
        size: 58
        weight: Font.Bold
        spacing: -0.02 * 58
    }

    // Padded 1:1 gradient mask + drop shadow on RHI so glyphs and shadow stay unclipped and unstretched; Software keeps tinted text.
    Loader {
        id: titleGradientEffect
        active: hero.useShaderEffects && !hero.showMarquee && title.text.length > 0
        readonly property real pad: 24 * hero.unit
        x: title.x - pad
        y: title.y - pad
        width: title.width + 2 * pad
        height: title.height + 2 * pad
        sourceComponent: Item {
            anchors.fill: parent
            Rectangle {
                id: titleGradientFill
                x: titleGradientEffect.pad
                y: titleGradientEffect.pad
                width: title.width
                height: title.height
                visible: false
                layer.enabled: true
                gradient: Gradient {
                    GradientStop { position: 0.18; color: "#FFFFFF" }
                    GradientStop { position: 1.0; color: hero.heroTitleTint }
                }
            }
            ShaderEffectSource {
                id: titleMaskSource
                sourceItem: title
                hideSource: true
                visible: false
                smooth: true
                textureSize: Qt.size(Math.max(1, Math.ceil(title.width * hero.pixelScale)), Math.max(1, Math.ceil(title.height * hero.pixelScale)))
            }
            Item {
                id: titleMaskedWrap
                anchors.fill: parent
                visible: false
                layer.enabled: true
                layer.smooth: true
                layer.textureSize: Qt.size(Math.max(1, Math.ceil(width * hero.pixelScale)), Math.max(1, Math.ceil(height * hero.pixelScale)))
                MultiEffect {
                    x: titleGradientEffect.pad
                    y: titleGradientEffect.pad
                    width: title.width
                    height: title.height
                    source: titleGradientFill
                    autoPaddingEnabled: false
                    shadowEnabled: false
                    maskEnabled: true
                    maskSource: titleMaskSource
                    maskThresholdMin: 0.5
                    maskSpreadAtMin: 1.0
                }
            }
            MultiEffect {
                anchors.fill: parent
                source: titleMaskedWrap
                autoPaddingEnabled: false
                shadowEnabled: true
                shadowColor: Qt.rgba(0, 0, 0, 0.58)
                shadowBlur: 0.35
                shadowVerticalOffset: 4 * hero.unit
            }
        }
    }

    // Hero metadata row with inline green Auto-Save Ready pill.
    Flow {
        id: heroMetaRow
        objectName: "heroMetaRow"
        x: 96 * hero.unit
        y: titleLine.y + titleLine.height + 14 * hero.unit
        width: titleLine.width
        spacing: 12 * hero.unit
        Line {
            id: facts
            objectName: "facts"
            unit: hero.unit
            width: Math.min(implicitWidth, heroMetaRow.width)
            text: hero.heroMetaText.length > 0 ? hero.heroMetaText : (hero.resuming ? (Device.clock.length >= 0 ? Words.playedFacts(Session.pausedSince, Session.played) : "") : (hero.currentTile ? hero.currentTile.facts : ""))
            color: ink.overScene
            elide: Text.ElideRight
            size: 17
            weight: Font.Normal
        }
        Rectangle {
            id: heroAutoSaveBadge
            objectName: "heroAutoSaveBadge"
            visible: hero.currentTile !== null && hero.heroHasResume
            width: Math.min(heroMetaRow.width, autoSaveDot.width + autoSaveWords.implicitWidth + 30 * hero.unit)
            height: 28 * hero.unit
            radius: height / 2
            color: hero.successBg
            border.width: 1 * hero.unit
            border.color: hero.successEdge
            Rectangle {
                id: autoSaveDot
                x: 11 * hero.unit
                anchors.verticalCenter: parent.verticalCenter
                width: 7 * hero.unit
                height: 7 * hero.unit
                radius: 3.5 * hero.unit
                color: hero.successDot
            }
            Line {
                id: autoSaveWords
                objectName: "heroAutoSaveWords"
                unit: hero.unit
                x: autoSaveDot.x + autoSaveDot.width + 7 * hero.unit
                anchors.verticalCenter: parent.verticalCenter
                width: Math.max(20 * hero.unit, parent.width - x - 11 * hero.unit)
                text: hero.resuming ? (Device.clock.length >= 0 ? Words.stateReadyPill(true, Session.pausedSince) : "") : (hero.currentTile && hero.currentTile.stateWords.length > 0 ? hero.currentTile.stateWords : Words.homeSaveStateReady)
                color: hero.successInk
                elide: Text.ElideRight
                size: 13
                weight: Font.DemiBold
            }
        }
    }

    Line {
        id: heroBlurb
        objectName: "heroBlurb"
        unit: hero.unit
        readonly property real blurbCap: 720 * hero.unit
        readonly property real availH: Math.max(48 * hero.unit, hero.recentHeadingY - 20 * hero.unit - heroBlurb.y)
        x: 96 * hero.unit
        y: heroMetaRow.y + heroMetaRow.height + 12 * hero.unit
        width: Math.min(heroBlurb.blurbCap, titleLine.width)
        visible: hero.heroDescription.length > 0
        text: hero.heroDescription
        color: ink.overSceneSub
        wrapMode: Text.WordWrap
        maximumLineCount: Math.max(2, Math.floor(heroBlurb.availH / (heroBlurb.lineHeight * hero.unit)))
        elide: Text.ElideRight
        lineHeightMode: Text.FixedHeight
        lineHeight: 1.42 * 17
        size: 17
        weight: Font.Normal
    }

    // Right-hand Hero Media Stage: 640x360 video/still frame with overlapping 192x246 3D box art.
    Item {
        id: heroMedia
        objectName: "heroMedia"
        x: parent.width - 96 * hero.unit - width
        y: 136 * hero.unit
        width: 780 * hero.unit
        height: 364 * hero.unit
        visible: hero.currentTile !== null && (hero.heroPicture.length > 0 || (hero.resuming && Session.frame !== null) || (Library.previewShowing && Library.previewFrame !== null)) && hero.encoreHanded > 0.1
        opacity: hero.encoreMainOpacity
        ShaderEffectSource {
            id: pausedTexture
            readonly property Item frame: Session.frame
            sourceItem: hero.resuming && heroMedia.visible ? pausedTexture.frame : null
            hideSource: false
            visible: false
            textureSize: Qt.size(Math.max(1, Math.ceil(heroPreviewFrame.width * hero.pixelScale)), Math.max(1, Math.ceil(heroPreviewFrame.height * hero.pixelScale)))
        }
        ShaderEffectSource {
            id: previewTexture
            readonly property Item frame: Library.previewFrame
            sourceItem: !hero.resuming && Library.previewShowing && heroMedia.visible ? previewTexture.frame : null
            live: true
            hideSource: false
            visible: false
            textureSize: Qt.size(Math.max(1, Math.ceil(heroPreviewFrame.width * hero.pixelScale)), Math.max(1, Math.ceil(heroPreviewFrame.height * hero.pixelScale)))
        }
        Rectangle {
            id: heroPreviewFrame
            objectName: "heroPreviewFrame"
            x: parent.width - width
            y: 0
            width: 640 * hero.unit
            height: 360 * hero.unit
            radius: 18 * hero.unit
            color: "#05060B"
            border.width: 1.5 * hero.unit
            border.color: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 0.28)
            TapHandler {
                onTapped: (point) => {
                    if (point.position.x < previewMuteBadge.x || point.position.x > previewMuteBadge.x + previewMuteBadge.width || point.position.y < previewMuteBadge.y || point.position.y > previewMuteBadge.y + previewMuteBadge.height)
                        Actions.openPage(hero.currentTile?.key ?? "")
                }
            }
            RoundPicture {
                objectName: "heroPreviewPicture"
                readonly property bool backdrop: true
                anchors.fill: parent
                visible: !(hero.resuming && Session.frame !== null) && !(Library.previewShowing && Library.previewFrame !== null)
                source: heroMedia.visible ? hero.heroPicture : ""
                radius: 18 * hero.unit
                crop: true
                pixelScale: hero.pixelScale
            }
            Shape {
                id: livePreviewStage
                objectName: "heroVideoPicture"
                readonly property bool backdrop: true
                anchors.fill: parent
                visible: !hero.resuming && Library.previewShowing && Library.previewFrame !== null
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    strokeColor: "transparent"
                    fillColor: "transparent"
                    fillItem: previewTexture
                    fillTransform: PlanarTransform.fromScale(livePreviewStage.width / Math.max(1, previewTexture.textureSize.width), livePreviewStage.height / Math.max(1, previewTexture.textureSize.height))
                    PathRectangle {
                        width: livePreviewStage.width
                        height: livePreviewStage.height
                        radius: 18 * hero.unit
                    }
                }
            }
            Shape {
                id: liveSessionStage
                objectName: "heroSessionPicture"
                readonly property bool backdrop: true
                anchors.fill: parent
                visible: hero.resuming && Session.frame !== null
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    strokeColor: "transparent"
                    fillColor: "transparent"
                    fillItem: pausedTexture
                    fillTransform: PlanarTransform.fromScale(liveSessionStage.width / Math.max(1, pausedTexture.textureSize.width), liveSessionStage.height / Math.max(1, pausedTexture.textureSize.height))
                    PathRectangle {
                        width: liveSessionStage.width
                        height: liveSessionStage.height
                        radius: 18 * hero.unit
                    }
                }
            }
            Rectangle {
                anchors.fill: parent
                radius: 18 * hero.unit
                gradient: Gradient {
                    GradientStop { position: 0.0; color: Qt.rgba(5 / 255, 6 / 255, 11 / 255, 0.36) }
                    GradientStop { position: 0.28; color: "transparent" }
                    GradientStop { position: 0.66; color: "transparent" }
                    GradientStop { position: 1.0; color: Qt.rgba(5 / 255, 6 / 255, 11 / 255, 0.84) }
                }
            }
            // Top-left preview mode badge (VIDEO PREVIEW / SCREENSHOT STILL).
            Rectangle {
                objectName: "heroPreviewBadge"
                x: 14 * hero.unit
                y: 12 * hero.unit
                width: previewBadgeRow.implicitWidth + 22 * hero.unit
                height: 26 * hero.unit
                radius: height / 2
                color: "#CC05060B"
                border.width: 1 * hero.unit
                border.color: Qt.rgba(1, 1, 1, 0.16)
                Row {
                    id: previewBadgeRow
                    anchors.centerIn: parent
                    spacing: 7 * hero.unit
                    Rectangle {
                        width: 7 * hero.unit
                        height: 7 * hero.unit
                        radius: 3.5 * hero.unit
                        anchors.verticalCenter: parent.verticalCenter
                        color: hero.previewIsVideo ? hero.successDot : hero.stillDot
                    }
                    Line {
                        objectName: "heroPreviewBadgeWords"
                        unit: hero.unit
                        anchors.verticalCenter: parent.verticalCenter
                        text: hero.previewIsVideo ? Words.homeVideoPreview : Words.homeScreenshotStill
                        capitalization: Font.AllUppercase
                        color: "#F4F1EC"
                        size: 11.5
                        weight: Font.DemiBold
                        spacing: 0.06 * 11.5
                    }
                }
            }
            // Top-right mute toggle pill (Muted (R3) / Audio On (R3)).
            Rectangle {
                id: previewMuteBadge
                objectName: "heroPreviewMute"
                x: parent.width - width - 14 * hero.unit
                y: 12 * hero.unit
                width: previewMuteWords.implicitWidth + 22 * hero.unit
                height: 26 * hero.unit
                radius: height / 2
                color: "#CC05060B"
                border.width: 1 * hero.unit
                border.color: Qt.rgba(1, 1, 1, 0.16)
                TapHandler {
                    onTapped: hero.toggleMuteRequested()
                }
                Line {
                    id: previewMuteWords
                    objectName: "heroPreviewMuteWords"
                    unit: hero.unit
                    anchors.centerIn: parent
                    text: hero.previewMuted ? Words.homeMutedR3 : Words.homeAudioOnR3
                    color: "#DCE0EC"
                    size: 11.5
                    weight: Font.Medium
                }
            }
            // Bottom progress track and clock shown while a video preview clip is playing.
            Item {
                id: videoProgressRow
                objectName: "heroPreviewProgress"
                visible: !hero.resuming && Library.previewShowing && Library.previewDuration > 0
                x: 16 * hero.unit
                y: parent.height - 26 * hero.unit
                width: parent.width - 32 * hero.unit
                height: 16 * hero.unit
                Rectangle {
                    id: videoTrack
                    objectName: "heroPreviewTrack"
                    x: 0
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.max(40 * hero.unit, parent.width - videoClock.implicitWidth - 12 * hero.unit)
                    height: 4 * hero.unit
                    radius: 2 * hero.unit
                    color: Qt.rgba(1, 1, 1, 0.22)
                    Rectangle {
                        width: parent.width * Math.max(0, Math.min(1, Library.previewPosition / Math.max(1, Library.previewDuration)))
                        height: parent.height
                        radius: parent.radius
                        color: "#F6E7D8"
                    }
                }
                Line {
                    id: videoClock
                    objectName: "heroPreviewClock"
                    unit: hero.unit
                    x: parent.width - implicitWidth
                    anchors.verticalCenter: parent.verticalCenter
                    family: Tokens.faceCode
                    text: Words.clipProgressLine(Library.previewPosition, Library.previewDuration)
                    color: "#F4F1EC"
                    size: 11.5
                    weight: Font.Medium
                }
            }
        }
        // Overlapping 3D box art perched on lower-left corner of preview stage with alpha-aware shadow on RHI.
        Item {
            id: heroBoxOverlay
            objectName: "heroBoxOverlay"
            z: 2
            x: 0
            y: parent.height - height - 8 * hero.unit
            width: 192 * hero.unit
            height: 246 * hero.unit
            visible: hero.heroBox3d.length > 0 || hero.heroCover.length > 0
            readonly property real shadowPad: 28 * hero.unit
            Item {
                id: heroBox3dPadWrap
                x: -heroBoxOverlay.shadowPad
                y: -heroBoxOverlay.shadowPad
                width: heroBoxOverlay.width + 2 * heroBoxOverlay.shadowPad
                height: heroBoxOverlay.height + 2 * heroBoxOverlay.shadowPad
                visible: hero.heroBox3d.length > 0 && !heroBox3dShadow.active
                layer.enabled: hero.useShaderEffects && hero.heroBox3d.length > 0
                layer.smooth: true
                Image {
                    id: heroBox3dImg
                    objectName: "heroBoxArt3d"
                    x: heroBoxOverlay.shadowPad
                    y: heroBoxOverlay.shadowPad
                    width: heroBoxOverlay.width
                    height: heroBoxOverlay.height
                    source: heroMedia.visible && hero.heroBox3d.length > 0 ? hero.heroBox3d : ""
                    fillMode: Image.PreserveAspectFit
                    horizontalAlignment: Image.AlignLeft
                    verticalAlignment: Image.AlignBottom
                    asynchronous: true
                }
            }
            Loader {
                id: heroBox3dShadow
                active: hero.useShaderEffects && hero.heroBox3d.length > 0 && heroBox3dImg.status === Image.Ready
                x: heroBox3dPadWrap.x
                y: heroBox3dPadWrap.y
                width: heroBox3dPadWrap.width
                height: heroBox3dPadWrap.height
                sourceComponent: MultiEffect {
                    anchors.fill: parent
                    source: heroBox3dPadWrap
                    autoPaddingEnabled: false
                    shadowEnabled: true
                    shadowColor: Qt.rgba(0, 0, 0, 0.72)
                    shadowBlur: 0.48
                    shadowVerticalOffset: 10 * hero.unit
                }
            }
            Glow {
                objectName: "heroBoxGlow"
                x: heroCoverImg.paintedX
                y: heroCoverImg.paintedY
                width: heroCoverImg.paintedWidth
                height: heroCoverImg.paintedHeight
                visible: heroCoverImg.visible && heroCoverImg.paintedWidth > 0 && heroCoverImg.paintedHeight > 0
                radius: 12 * hero.unit
                color: Qt.rgba(0, 0, 0, 0.72)
                blur: 28 * hero.unit
                offsetY: 12 * hero.unit
                pixelScale: hero.pixelScale
            }
            RoundPicture {
                id: heroCoverImg
                objectName: "heroBoxArt"
                anchors.fill: parent
                visible: hero.heroBox3d.length === 0 && hero.heroCover.length > 0
                source: heroMedia.visible && hero.heroBox3d.length === 0 ? hero.heroCover : ""
                radius: 12 * hero.unit
                crop: false
                pixelScale: hero.pixelScale
            }
        }
    }
}
