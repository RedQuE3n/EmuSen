pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Right stage viewport and foot bar for ResumeEclipse: live slot screenshot, cover plate, and unscraped fallback.
Item {
    id: viewportColumn
    objectName: "eclipseResumeStageCol"
    required property var host

    readonly property bool stageWaitingPicture: viewportColumn.host.session.resumePicture.length > 0 && (stageImage.status === Image.Loading || stageImage.status === Image.Null)
    readonly property bool stageCoverWaiting: viewportColumn.host.cover.length > 0 && (stageCover.status === Image.Loading || stageCover.status === Image.Null)
    readonly property bool stageHasPicture: viewportColumn.host.session.resumePicture.length > 0 && stageImage.status === Image.Ready
    readonly property bool stageHasCover: !viewportColumn.stageHasPicture && !viewportColumn.stageWaitingPicture && viewportColumn.host.cover.length > 0 && stageCover.status === Image.Ready
    readonly property bool stageShowTier2: !viewportColumn.stageHasPicture && !viewportColumn.stageWaitingPicture && !viewportColumn.stageHasCover && !viewportColumn.stageCoverWaiting

    component FallbackPill: Rectangle {
        id: pill
        required property string pillText
        required property real maxWidth
        anchors.horizontalCenter: parent.horizontalCenter
        width: Math.min(pill.maxWidth, pillRow.implicitWidth + 28 * viewportColumn.host.u)
        height: Math.max(34 * viewportColumn.host.u, 26 / viewportColumn.host.canvasUnit)
        radius: height / 2
        color: ThemeInk.glassPill
        border.width: Math.max(1, 1 * viewportColumn.host.u)
        border.color: ThemeInk.coronaSoft

        Row {
            id: pillRow
            anchors.centerIn: parent
            spacing: 8 * viewportColumn.host.u

            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                width: Math.max(7 * viewportColumn.host.u, 5 / viewportColumn.host.canvasUnit)
                height: width
                radius: width / 2
                color: ThemeInk.corona
            }

            CardLine {
                anchors.verticalCenter: parent.verticalCenter
                unit: viewportColumn.host.u
                text: pill.pillText
                size: Math.max(14, Math.ceil(12 / viewportColumn.host.screenPerBoard))
                color: Kit.Tokens.text
                elide: Text.ElideRight
            }
        }
    }

    Item {
        id: stageWellWrap
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        height: Math.min(888 * viewportColumn.host.u, Math.max(100 * viewportColumn.host.u, viewportColumn.height - stageFoot.height - 18 * viewportColumn.host.u))

        Kit.Glow {
            anchors.fill: stageWell
            radius: 24 * viewportColumn.host.u
            color: ThemeInk.shadowHeavy
            blur: 96 * viewportColumn.host.u
            offsetY: 32 * viewportColumn.host.u
            pixelScale: viewportColumn.host.pixelScale
        }

        Kit.Glow {
            anchors.fill: stageWell
            radius: 24 * viewportColumn.host.u
            color: Qt.alpha(ThemeInk.rose, 0.16)
            blur: 60 * viewportColumn.host.u
            pixelScale: viewportColumn.host.pixelScale
        }

        Rectangle {
            id: stageWell
            objectName: "eclipseResumeStageWell"
            anchors.fill: parent
            radius: 24 * viewportColumn.host.u
            color: Qt.rgba(0, 0, 0, 1)
            clip: GraphicsInfo.api === GraphicsInfo.Software

            Item {
                id: stageLayers
                anchors.fill: parent

                // Pure black well behind slot 0 screenshot without prematurely hiding background while loading.
                Rectangle {
                    anchors.fill: parent
                    radius: stageWell.radius
                    color: Qt.rgba(0, 0, 0, 1)
                    visible: viewportColumn.stageHasPicture || viewportColumn.stageWaitingPicture
                }

                // Slot 0 screenshot without sourceSize so implicitWidth/Height stay native.
                Image {
                    id: stageImage
                    objectName: "eclipseResumeStageImage"
                    anchors.fill: parent
                    source: viewportColumn.host.session.resumePicture
                    fillMode: Image.PreserveAspectFit
                    asynchronous: true
                    cache: false
                    visible: viewportColumn.stageHasPicture
                    smooth: !(stageImage.paintedWidth > 0 && stageImage.implicitWidth > 0 && stageImage.paintedWidth * viewportColumn.host.pixelScale >= stageImage.implicitWidth * 2 && stageImage.implicitHeight <= 288)
                }

                // Tier 1 fallback: procedural art plate + fitted game cover + pill.
                Item {
                    id: tier1Stage
                    objectName: "eclipseResumeCoverPlate"
                    anchors.fill: parent
                    visible: viewportColumn.stageHasCover

                    EclipseArtPlate {
                        anchors.fill: parent
                        unit: viewportColumn.host.u
                        pixelScale: viewportColumn.host.pixelScale
                        radius: 24
                        cover: ""
                        slot: 0
                    }

                    Column {
                        anchors.centerIn: parent
                        spacing: 18 * viewportColumn.host.u

                        Item {
                            anchors.horizontalCenter: parent.horizontalCenter
                            width: Math.min(stageWell.width * 0.42, 320 * viewportColumn.host.u)
                            height: Math.min(stageWell.height * 0.56, 420 * viewportColumn.host.u)

                            Kit.Glow {
                                anchors.fill: stageCover
                                radius: 12 * viewportColumn.host.u
                                color: ThemeInk.shadowHeavy
                                blur: 32 * viewportColumn.host.u
                                offsetY: 12 * viewportColumn.host.u
                                pixelScale: viewportColumn.host.pixelScale
                            }

                            Kit.RoundPicture {
                                id: stageCover
                                objectName: "eclipseResumeCoverImage"
                                anchors.fill: parent
                                source: !viewportColumn.stageHasPicture && !viewportColumn.stageWaitingPicture ? viewportColumn.host.cover : ""
                                radius: 12 * viewportColumn.host.u
                                pixelScale: viewportColumn.host.pixelScale
                                crop: false
                            }
                        }

                        FallbackPill {
                            objectName: "eclipseResumeFallbackPill"
                            maxWidth: stageWell.width - 48 * viewportColumn.host.u
                            pillText: Words.resumeNoPreview
                        }
                    }
                }

                // Tier 2 fallback: unscraped ROM surface plate + crescent emblem + state pill.
                Rectangle {
                    id: tier2Stage
                    objectName: "eclipseResumeTier2Plate"
                    anchors.fill: parent
                    radius: stageWell.radius
                    visible: viewportColumn.stageShowTier2
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: ThemeInk.surfaceRaised }
                        GradientStop { position: 1.0; color: ThemeInk.surface }
                    }

                    Shape {
                        anchors.fill: parent
                        preferredRendererType: Shape.CurveRenderer
                        ShapePath {
                            strokeColor: "transparent"
                            fillGradient: RadialGradient {
                                centerX: tier2Stage.width * 0.5
                                centerY: tier2Stage.height * 0.42
                                centerRadius: tier2Stage.width * 0.45
                                focalX: tier2Stage.width * 0.5
                                focalY: tier2Stage.height * 0.42
                                GradientStop { position: 0.0; color: ThemeInk.coronaGlowSoft }
                                GradientStop { position: 1.0; color: "transparent" }
                            }
                            PathRectangle {
                                width: tier2Stage.width
                                height: tier2Stage.height
                                radius: stageWell.radius
                            }
                        }
                    }

                    Column {
                        anchors.centerIn: parent
                        spacing: 20 * viewportColumn.host.u

                        Rectangle {
                            objectName: "eclipseResumeTier2Crescent"
                            anchors.horizontalCenter: parent.horizontalCenter
                            width: 88 * viewportColumn.host.u
                            height: 88 * viewportColumn.host.u
                            radius: width / 2
                            color: ThemeInk.voidFill
                            border.width: Math.max(1.5, 1.5 * viewportColumn.host.u)
                            border.color: ThemeInk.coronaSoft

                            Kit.Glow {
                                anchors.fill: parent
                                radius: parent.radius
                                color: ThemeInk.coronaGlowSoft
                                blur: 28 * viewportColumn.host.u
                                pixelScale: viewportColumn.host.pixelScale
                            }

                            Shape {
                                width: 34
                                height: 34
                                x: (parent.width - 40 * viewportColumn.host.u) / 2
                                y: (parent.height - 40 * viewportColumn.host.u) / 2
                                scale: (40 * viewportColumn.host.u) / 34
                                transformOrigin: Item.TopLeft
                                preferredRendererType: Shape.CurveRenderer
                                ShapePath {
                                    fillColor: ThemeInk.corona
                                    strokeColor: "transparent"
                                    fillRule: ShapePath.OddEvenFill
                                    PathSvg { path: Marks.menuCrescent }
                                }
                            }
                        }

                        FallbackPill {
                            objectName: "eclipseResumeTier2Pill"
                            maxWidth: stageWell.width - 48 * viewportColumn.host.u
                            pillText: Words.resumeFootLine(viewportColumn.host.session.resumeWhen)
                        }
                    }
                }
            }

            ShaderEffectSource {
                id: stageTex
                sourceItem: GraphicsInfo.api !== GraphicsInfo.Software ? stageLayers : null
                hideSource: GraphicsInfo.api !== GraphicsInfo.Software
                live: true
                visible: false
                textureSize: Qt.size(Math.max(1, Math.ceil(stageWell.width * viewportColumn.host.pixelScale * Screen.devicePixelRatio)), Math.max(1, Math.ceil(stageWell.height * viewportColumn.host.pixelScale * Screen.devicePixelRatio)))
            }

            Shape {
                anchors.fill: parent
                visible: GraphicsInfo.api !== GraphicsInfo.Software
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    strokeColor: "transparent"
                    fillColor: "transparent"
                    fillItem: stageTex
                    fillTransform: PlanarTransform.fromScale(stageWell.width / Math.max(1, stageTex.textureSize.width), stageWell.height / Math.max(1, stageTex.textureSize.height))
                    PathRectangle {
                        width: stageWell.width
                        height: stageWell.height
                        radius: stageWell.radius
                    }
                }
            }

            Rectangle {
                id: stageBorderOverlay
                objectName: "eclipseResumeStageBorder"
                anchors.fill: parent
                z: 10
                radius: stageWell.radius
                color: "transparent"
                border.width: Math.max(1, 2 * viewportColumn.host.u)
                border.color: Qt.alpha(ThemeInk.corona, 0.28)
            }
        }
    }

    Item {
        id: stageFoot
        objectName: "eclipseResumeStageFoot"
        anchors.top: stageWellWrap.bottom
        anchors.topMargin: (viewportColumn.host.desktopMode ? 10 : 18) * viewportColumn.host.u
        anchors.left: parent.left
        anchors.right: parent.right
        height: Math.max(44 * viewportColumn.host.u, 32 / viewportColumn.host.canvasUnit)

        CardLine {
            objectName: "eclipseResumeStageCaption"
            anchors.left: parent.left
            anchors.leftMargin: 4 * viewportColumn.host.u
            anchors.right: stageMetaPill.left
            anchors.rightMargin: 16 * viewportColumn.host.u
            anchors.verticalCenter: parent.verticalCenter
            unit: viewportColumn.host.u
            text: Words.resumeFootLine(viewportColumn.host.session.resumeWhen)
            size: Math.max(18, Math.ceil(13 / viewportColumn.host.screenPerBoard))
            color: ThemeInk.body
            elide: Text.ElideRight
        }

        Rectangle {
            id: stageMetaPill
            objectName: "eclipseResumeStageMetaPill"
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            visible: !viewportColumn.stageWaitingPicture && !(viewportColumn.host.cover.length > 0 && viewportColumn.stageCoverWaiting && !viewportColumn.stageHasPicture)
            width: metaText.width + 28 * viewportColumn.host.u
            height: Math.max(34 * viewportColumn.host.u, 26 / viewportColumn.host.canvasUnit)
            radius: height / 2
            color: Kit.Tokens.surface
            border.width: Math.max(1, 1 * viewportColumn.host.u)
            border.color: ThemeInk.hairline

            CardLine {
                id: metaText
                objectName: "eclipseResumeStageMetaText"
                anchors.centerIn: parent
                unit: viewportColumn.host.u
                text: Words.resumeStageMeta(viewportColumn.stageHasPicture ? stageImage.implicitWidth : 0, viewportColumn.stageHasPicture ? stageImage.implicitHeight : 0)
                size: Math.max(14, Math.ceil(12 / viewportColumn.host.screenPerBoard))
                family: Kit.Tokens.faceCode
                color: ThemeInk.muted
            }
        }
    }
}
