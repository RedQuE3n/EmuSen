pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Left docked control column for ResumeEclipse: header, game identity, prompt, choices list, and caption.
Item {
    id: leftDockWrap
    required property var host

    readonly property alias actionList: actionList

    Kit.Glow {
        anchors.fill: leftDock
        radius: 28 * leftDockWrap.host.u
        color: ThemeInk.shadowHeavy
        blur: 80 * leftDockWrap.host.u
        offsetX: 24 * leftDockWrap.host.u
        pixelScale: leftDockWrap.host.pixelScale
    }

    Rectangle {
        id: leftDock
        objectName: "eclipseResumeDock"
        anchors.fill: parent
        radius: 28 * leftDockWrap.host.u
        border.width: Math.max(1, 1 * leftDockWrap.host.u)
        border.color: ThemeInk.hairline
        gradient: Gradient {
            GradientStop { position: 0.0; color: ThemeInk.surfaceRaised }
            GradientStop { position: 0.58; color: ThemeInk.inputSurface }
            GradientStop { position: 1.0; color: ThemeInk.surface }
        }

        Rectangle {
            objectName: "eclipseResumeDockCoronaEdge"
            x: parent.width - width
            y: 96 * leftDockWrap.host.u
            width: Math.max(1, 2 * leftDockWrap.host.u)
            height: Math.max(24 * leftDockWrap.host.u, parent.height - 192 * leftDockWrap.host.u)
            gradient: Gradient {
                GradientStop { position: 0.0; color: "transparent" }
                GradientStop { position: 0.5; color: ThemeInk.corona }
                GradientStop { position: 1.0; color: "transparent" }
            }
            Kit.Glow {
                anchors.fill: parent
                color: ThemeInk.coronaGlowSoft
                blur: 24 * leftDockWrap.host.u
                spread: 3 * leftDockWrap.host.u
                pixelScale: leftDockWrap.host.pixelScale
            }
        }

        Item {
            id: dockInner
            anchors.fill: parent
            anchors.topMargin: (leftDockWrap.host.desktopMode ? 18 : 38) * leftDockWrap.host.u
            anchors.bottomMargin: (leftDockWrap.host.desktopMode ? 16 : 36) * leftDockWrap.host.u
            anchors.leftMargin: (leftDockWrap.host.desktopMode ? 26 : 42) * leftDockWrap.host.u
            anchors.rightMargin: (leftDockWrap.host.desktopMode ? 26 : 42) * leftDockWrap.host.u

            Item {
                id: dockTopBar
                anchors.top: parent.top
                anchors.left: parent.left
                anchors.right: parent.right
                height: Math.max(28 * leftDockWrap.host.u, 22 / leftDockWrap.host.canvasUnit)

                Row {
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 12 * leftDockWrap.host.u

                    Item {
                        objectName: "eclipseResumeHeaderMark"
                        width: 28 * leftDockWrap.host.u
                        height: 28 * leftDockWrap.host.u
                        anchors.verticalCenter: parent.verticalCenter

                        Shape {
                            width: 34
                            height: 34
                            scale: (28 * leftDockWrap.host.u) / 34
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

                    CardLine {
                        objectName: "eclipseResumeHeaderTitle"
                        anchors.verticalCenter: parent.verticalCenter
                        unit: leftDockWrap.host.u
                        text: Words.resumeLaunch
                        size: Math.max(19, Math.ceil(14 / leftDockWrap.host.screenPerBoard))
                        weight: Font.DemiBold
                        color: ThemeInk.muted
                    }
                }

                CardLine {
                    objectName: "eclipseResumeHeaderClock"
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    visible: text.length > 0
                    unit: leftDockWrap.host.u
                    text: Words.statusClock(leftDockWrap.host.battery, leftDockWrap.host.clock ? leftDockWrap.host.clock.shortTime : "")
                    size: Math.max(19, Math.ceil(14 / leftDockWrap.host.screenPerBoard))
                    weight: Font.Normal
                    color: ThemeInk.muted
                }
            }

            Column {
                id: identityBlock
                anchors.top: dockTopBar.bottom
                anchors.topMargin: (leftDockWrap.host.desktopMode ? 14 : 32) * leftDockWrap.host.u
                anchors.left: parent.left
                anchors.right: parent.right

                Row {
                    id: eyebrowRow
                    width: parent.width
                    height: Math.max(24 * leftDockWrap.host.u, eyebrowLeft.height)
                    spacing: 8 * leftDockWrap.host.u
                    visible: leftDockWrap.host.session.resumeConsole.length > 0 || leftDockWrap.host.session.resumeCore.length > 0

                    CardLine {
                        id: eyebrowLeft
                        objectName: "eclipseResumeEyebrowLeft"
                        anchors.verticalCenter: parent.verticalCenter
                        visible: text.length > 0
                        unit: leftDockWrap.host.u
                        text: Words.resumeEyebrowLeft(leftDockWrap.host.session.resumeConsole, leftDockWrap.host.session.resumeCore.length > 0)
                        size: Math.max(16.5, Math.ceil(12 / leftDockWrap.host.screenPerBoard))
                        weight: Font.DemiBold
                        spacing: 0.18 * size
                        capitalization: Font.AllUppercase
                        color: ThemeInk.rose
                    }

                    CardPlanet {
                        objectName: "eclipseResumePlanet"
                        anchors.verticalCenter: parent.verticalCenter
                        visible: leftDockWrap.host.session.resumePlanet >= -1
                        unit: leftDockWrap.host.u
                        pixelScale: leftDockWrap.host.pixelScale
                        side: 20
                        planet: leftDockWrap.host.session.resumePlanet
                    }

                    CardLine {
                        objectName: "eclipseResumeEyebrowCore"
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.min(implicitWidth, Math.max(0, eyebrowRow.width - eyebrowLeft.width - (leftDockWrap.host.session.resumePlanet >= -1 ? 28 * leftDockWrap.host.u : 0) - (eyebrowCoreSym.visible ? eyebrowCoreSym.width + 8 * leftDockWrap.host.u : 0) - 16 * leftDockWrap.host.u))
                        visible: text.length > 0
                        unit: leftDockWrap.host.u
                        text: Words.resumeEyebrowCore(leftDockWrap.host.session.resumeCore)
                        size: Math.max(16.5, Math.ceil(12 / leftDockWrap.host.screenPerBoard))
                        weight: Font.DemiBold
                        spacing: 0.18 * size
                        capitalization: Font.AllUppercase
                        color: ThemeInk.rose
                        elide: Text.ElideRight
                    }

                    CoreSymbol {
                        id: eyebrowCoreSym
                        objectName: "eclipseResumeCoreSymbol"
                        anchors.verticalCenter: parent.verticalCenter
                        name: leftDockWrap.host.session.resumeCore
                        libretro: leftDockWrap.host.session.resumePlanet === -1
                        unit: leftDockWrap.host.u
                        side: 15
                        fallbackInk: ThemeInk.rose
                        cut: ThemeInk.surface
                    }
                }

                Item { width: 1; height: (leftDockWrap.host.desktopMode ? 6 : 14) * leftDockWrap.host.u; visible: eyebrowRow.visible }

                CardLine {
                    id: gameTitleText
                    objectName: "eclipseResumeTitle"
                    width: parent.width
                    unit: leftDockWrap.host.u
                    text: leftDockWrap.host.resolvedTitle
                    size: Math.max(leftDockWrap.host.resolvedTitle.length > 28 ? 34 : 40, Math.ceil(22 / leftDockWrap.host.screenPerBoard))
                    weight: Font.DemiBold
                    lineHeight: 1.12
                    lineHeightMode: Text.ProportionalHeight
                    spacing: -0.02 * size
                    color: Kit.Tokens.text
                    wrapMode: Text.Wrap
                    maximumLineCount: 3
                    elide: Text.ElideRight
                }

                Item { width: 1; height: (leftDockWrap.host.desktopMode ? 10 : 20) * leftDockWrap.host.u }

                Rectangle {
                    id: savedPill
                    objectName: "eclipseResumeSavedPill"
                    implicitWidth: Math.min(parent.width, savedPillRow.implicitWidth + 20 * leftDockWrap.host.u)
                    width: implicitWidth
                    height: Math.max(36 * leftDockWrap.host.u, 28 / leftDockWrap.host.canvasUnit)
                    radius: height / 2
                    color: Qt.alpha(Kit.Tokens.surface, 0.65)
                    border.width: Math.max(1, 1 * leftDockWrap.host.u)
                    border.color: Qt.alpha(ThemeInk.corona, 0.34)

                    Row {
                        id: savedPillRow
                        anchors.verticalCenter: parent.verticalCenter
                        anchors.left: parent.left
                        anchors.leftMargin: 7 * leftDockWrap.host.u
                        spacing: 10 * leftDockWrap.host.u

                        Rectangle {
                            objectName: "eclipseResumeHerePill"
                            anchors.verticalCenter: parent.verticalCenter
                            width: hereLabel.width + 18 * leftDockWrap.host.u
                            height: Math.max(22 * leftDockWrap.host.u, 18 / leftDockWrap.host.canvasUnit)
                            radius: height / 2
                            color: ThemeInk.corona

                            CardLine {
                                id: hereLabel
                                anchors.centerIn: parent
                                unit: leftDockWrap.host.u
                                text: Words.resumeHere
                                size: Math.max(11.5, Math.ceil(10 / leftDockWrap.host.screenPerBoard))
                                weight: Font.Bold
                                spacing: 0.08 * size
                                color: ThemeInk.overAccent
                            }
                        }

                        CardLine {
                            id: savedBadgeText
                            objectName: "eclipseResumeSavedLine"
                            anchors.verticalCenter: parent.verticalCenter
                            width: Math.min(implicitWidth, dockInner.width - hereLabel.width - 54 * leftDockWrap.host.u)
                            unit: leftDockWrap.host.u
                            text: Words.resumeSavedLine(leftDockWrap.host.session.resumeWhen)
                            size: Math.max(15.5, Math.ceil(12 / leftDockWrap.host.screenPerBoard))
                            weight: Font.Normal
                            color: Kit.Tokens.text
                            elide: Text.ElideRight
                        }
                    }
                }
            }

            Item {
                id: promptBlock
                anchors.top: identityBlock.bottom
                anchors.topMargin: (leftDockWrap.host.desktopMode ? 12 : 28) * leftDockWrap.host.u
                anchors.left: parent.left
                anchors.right: parent.right
                height: promptTopRule.height + promptCol.anchors.topMargin + promptCol.height

                Rectangle {
                    id: promptTopRule
                    anchors.top: parent.top
                    anchors.left: parent.left
                    anchors.right: parent.right
                    height: Math.max(1, 1 * leftDockWrap.host.u)
                    color: ThemeInk.hairline
                }

                Column {
                    id: promptCol
                    anchors.top: promptTopRule.bottom
                    anchors.topMargin: (leftDockWrap.host.desktopMode ? 12 : 24) * leftDockWrap.host.u
                    anchors.left: parent.left
                    anchors.right: parent.right
                    spacing: (leftDockWrap.host.desktopMode ? 4 : 10) * leftDockWrap.host.u

                    CardLine {
                        objectName: "eclipseResumePromptTitle"
                        width: parent.width
                        unit: leftDockWrap.host.u
                        text: leftDockWrap.host.question.title
                        size: Math.max(26, Math.ceil(17 / leftDockWrap.host.screenPerBoard))
                        weight: Font.DemiBold
                        color: ThemeInk.corona
                        wrapMode: Text.Wrap
                        maximumLineCount: 2
                    }

                    CardLine {
                        objectName: "eclipseResumePromptBody"
                        width: parent.width
                        unit: leftDockWrap.host.u
                        text: leftDockWrap.host.question.sentences.length > 0 ? leftDockWrap.host.question.sentences[0] : ""
                        size: Math.max(19, Math.ceil(14 / leftDockWrap.host.screenPerBoard))
                        weight: Font.Light
                        lineHeight: leftDockWrap.host.desktopMode ? 1.32 : 1.46
                        lineHeightMode: Text.ProportionalHeight
                        color: ThemeInk.body
                        wrapMode: Text.Wrap
                        maximumLineCount: 3
                        elide: Text.ElideRight
                    }
                }
            }

            Item {
                id: actionsSlot
                objectName: "eclipseResumeActionsSlot"
                anchors.top: promptBlock.bottom
                anchors.bottom: dockCaptionBlock.top
                anchors.left: parent.left
                anchors.right: parent.right

                ListView {
                    id: actionList
                    objectName: "eclipseResumeChoices"
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.left: parent.left
                    anchors.right: parent.right
                    height: contentHeight
                    model: leftDockWrap.host.eclipseChoices
                    spacing: leftDockWrap.host.desktopMode ? Math.max(6 * leftDockWrap.host.u, 6 / leftDockWrap.host.canvasUnit) : 12 * leftDockWrap.host.u
                    focus: true
                    keyNavigationWraps: false
                    interactive: false
                    highlightMoveDuration: Kit.Tokens.instant
                    highlightResizeDuration: Kit.Tokens.instant
                    delegate: Kit.Walkable {
                        id: answer
                        required property string modelData
                        required property int index
                        readonly property bool current: ListView.isCurrentItem
                        objectName: "eclipseResumeAnswer." + answer.index
                        controller: leftDockWrap.host.controller
                        width: actionList.width
                        height: answer.current ? Math.max(72 * leftDockWrap.host.u, 48 / leftDockWrap.host.canvasUnit) : Math.max(66 * leftDockWrap.host.u, 48 / leftDockWrap.host.canvasUnit)
                        focus: answer.current
                        Accessible.role: Accessible.Button
                        Accessible.name: answer.modelData
                        onActiveFocusChanged: actionList.currentIndex = answer.activeFocus ? answer.index : actionList.currentIndex
                        onActivated: leftDockWrap.host.pick(answer.index)
                        Keys.onUpPressed: (event) => {
                            actionList.decrementCurrentIndex()
                            event.accepted = true
                        }
                        Keys.onLeftPressed: (event) => {
                            actionList.decrementCurrentIndex()
                            event.accepted = true
                        }
                        Keys.onDownPressed: (event) => {
                            actionList.incrementCurrentIndex()
                            event.accepted = true
                        }
                        Keys.onRightPressed: (event) => {
                            actionList.incrementCurrentIndex()
                            event.accepted = true
                        }
                        Keys.onTabPressed: (event) => {
                            actionList.currentIndex = (actionList.currentIndex + 1) % Math.max(1, actionList.count)
                            event.accepted = true
                        }
                        Keys.onBacktabPressed: (event) => {
                            actionList.currentIndex = (actionList.currentIndex + actionList.count - 1) % Math.max(1, actionList.count)
                            event.accepted = true
                        }
                        Keys.onSpacePressed: (event) => {
                            leftDockWrap.host.pick(answer.index)
                            event.accepted = true
                        }

                        EclipsePillHighlight {
                            objectName: "eclipseResumeAnswerHighlight." + answer.index
                            visible: answer.current
                            anchors.fill: parent
                            unit: leftDockWrap.host.u
                            pixelScale: leftDockWrap.host.pixelScale
                            radius: answer.height / 2
                            rowIndex: answer.index
                        }

                        Rectangle {
                            objectName: "eclipseResumeAnswerBg." + answer.index
                            anchors.fill: parent
                            radius: height / 2
                            color: answer.current ? Kit.Tokens.accent : Qt.alpha(Kit.Tokens.surface, 0.45)
                            border.width: answer.current ? 0 : Math.max(1, 2 * leftDockWrap.host.u)
                            border.color: ThemeInk.pillBorder
                        }

                        CardGlyph {
                            id: answerGlyph
                            objectName: "eclipseResumeAnswerGlyph." + answer.index
                            visible: answer.current || answer.index === 3
                            anchors.left: parent.left
                            anchors.leftMargin: 16 * leftDockWrap.host.u
                            anchors.verticalCenter: parent.verticalCenter
                            unit: leftDockWrap.host.u
                            family: leftDockWrap.host.padFamily
                            button: answer.index === 3 ? Kit.Pad.Back : Kit.Pad.Accept
                            side: 44
                            lead: answer.current
                            leads: answer.current
                            ring: Kit.Tokens.muted
                            ink: Kit.Tokens.text
                            leadFill: Kit.Tokens.surface
                            leadInk: Kit.Tokens.accent
                        }

                        CardLine {
                            id: primaryLabel
                            objectName: "eclipseResumeAnswerLabel." + answer.index
                            anchors.left: parent.left
                            anchors.leftMargin: answerGlyph.visible ? Math.max(74 * leftDockWrap.host.u, answerGlyph.width + 26 * leftDockWrap.host.u) : 26 * leftDockWrap.host.u
                            anchors.verticalCenter: parent.verticalCenter
                            unit: leftDockWrap.host.u
                            boardLine: true
                            text: answer.modelData
                            size: answer.current ? Math.max(21, Math.ceil(15 / leftDockWrap.host.screenPerBoard)) : Math.max(20, Math.ceil(14 / leftDockWrap.host.screenPerBoard))
                            weight: answer.current ? Font.DemiBold : Font.Normal
                            color: answer.current ? Kit.Tokens.overAccent : Kit.Tokens.text
                        }

                        CardLine {
                            objectName: "eclipseResumeAnswerSub." + answer.index
                            anchors.right: parent.right
                            anchors.rightMargin: 22 * leftDockWrap.host.u
                            anchors.left: primaryLabel.right
                            anchors.leftMargin: 10 * leftDockWrap.host.u
                            anchors.verticalCenter: parent.verticalCenter
                            horizontalAlignment: Text.AlignRight
                            elide: Text.ElideRight
                            unit: leftDockWrap.host.u
                            text: answer.index === 0
                                ? (leftDockWrap.host.session.resumeWhen.length > 0 ? leftDockWrap.host.session.resumeWhen : Words.resumeContinueFallbackSub)
                                : (answer.index === 1 ? Words.resumeStartAgainSub : (answer.index === 2 ? leftDockWrap.host.session.resumePickSlotSub : leftDockWrap.host.session.resumeCancelSub))
                            size: Math.max(15.5, Math.ceil(12.5 / leftDockWrap.host.screenPerBoard))
                            weight: Font.Normal
                            color: answer.current ? ThemeInk.overAccentMuted : ThemeInk.dim
                        }
                    }
                }
            }

            Item {
                id: dockCaptionBlock
                objectName: "eclipseResumeCaptionBlock"
                anchors.bottom: parent.bottom
                anchors.left: parent.left
                anchors.right: parent.right
                height: captionRule.height + captionLine.anchors.topMargin + captionLine.height

                Rectangle {
                    id: captionRule
                    anchors.top: parent.top
                    anchors.left: parent.left
                    anchors.right: parent.right
                    height: Math.max(1, 1 * leftDockWrap.host.u)
                    color: ThemeInk.hairline
                }

                CardLine {
                    id: captionLine
                    objectName: "eclipseResumeCaption"
                    anchors.top: captionRule.bottom
                    anchors.topMargin: (leftDockWrap.host.desktopMode ? 10 : 18) * leftDockWrap.host.u
                    anchors.left: parent.left
                    anchors.right: parent.right
                    unit: leftDockWrap.host.u
                    text: leftDockWrap.host.question.caption
                    size: Math.max(16, Math.ceil(13 / leftDockWrap.host.screenPerBoard))
                    weight: Font.Normal
                    lineHeight: leftDockWrap.host.desktopMode ? 1.32 : 1.46
                    lineHeightMode: Text.ProportionalHeight
                    color: ThemeInk.muted
                    wrapMode: Text.Wrap
                    maximumLineCount: 2
                    elide: Text.ElideRight
                }
            }
        }
    }
}
