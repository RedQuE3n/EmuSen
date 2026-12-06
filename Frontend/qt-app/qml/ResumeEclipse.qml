pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Docked Stage Resume Card (03-docked-stage.html) over the held unplayed game.
Kit.Sheet {
    id: root
    objectName: "eclipseResumeSheet"
    required property SessionModel session
    required property QuestionModel question
    property string titleText: ""
    property string cover: ""
    property LibraryModel library: null
    property Clock clock: null
    property int battery: -1
    property int padFamily: Kit.Families.Xbox
    property bool bigScreen: true
    property bool showing: false
    property bool awaiting: false
    readonly property real boardWidth: 1920
    readonly property real boardHeight: 1200
    readonly property string resolvedTitle: root.titleText.length > 0 ? root.titleText : root.session.resumeSubject
    readonly property real u: cardContainer.height / root.boardHeight
    readonly property real canvasUnit: canvas.unit
    readonly property real pixelScale: canvas.unit
    readonly property real screenPerBoard: Math.max(0.01, root.u * root.canvasUnit)
    readonly property bool desktopMode: !root.bigScreen
    readonly property real dockWidth: root.desktopMode ? Math.min(cardContainer.width * 0.36, Math.max(576 * root.u, 360)) : Math.min(576 * root.u, cardContainer.width * 0.34)
    readonly property real dockHeight: Math.max(200 * root.u, cardContainer.height - footer.height - (root.desktopMode ? 36 : 88) * root.u)
    readonly property bool stageWaitingPicture: viewportColumn.stageWaitingPicture
    readonly property bool stageCoverWaiting: viewportColumn.stageCoverWaiting
    readonly property bool stageHasPicture: viewportColumn.stageHasPicture
    readonly property bool stageHasCover: viewportColumn.stageHasCover
    readonly property bool stageShowTier2: viewportColumn.stageShowTier2
    readonly property var eclipseChoices: root.question.choices.length >= 2
        ? [root.session.resumeContinueLabel, root.session.resumeFreshLabel, root.session.resumePickSlotLabel, root.session.resumeCancelLabel]
        : root.question.choices

    signal chosen(int index)
    signal pick(int index)
    signal rearm()
    signal dismissed()

    anchors.centerIn: undefined
    parent: Overlay.overlay
    x: 0
    y: 0
    width: parent ? parent.width : 0
    height: parent ? parent.height : 0
    padding: 0
    background: null
    Overlay.modal: Item {}
    closePolicy: Popup.NoAutoClose

    onRearm: {
        leftDockWrap.actionList.currentIndex = 0
        root.awaiting = true
    }
    onPick: (index) => {
        if (!root.awaiting)
            return
        root.awaiting = false
        root.chosen(index)
        if (root.showing && root.opened) {
            leftDockWrap.actionList.currentIndex = 0
            root.awaiting = true
        }
    }
    onDismissed: root.pick(-1)
    onAboutToShow: {
        root.controller.sheetOpen = true
        root.rearm()
        leftDockWrap.actionList.forceActiveFocus()
    }
    onOpened: leftDockWrap.actionList.forceActiveFocus()
    onVisibleChanged: if (!root.visible) root.controller.sheetOpen = false
    onShowingChanged: {
        if (root.showing)
            root.rearm()
        else
            root.awaiting = false
    }
    onClosed: {
        if (root.showing) {
            root.open()
            root.rearm()
        } else if (root.awaiting) {
            root.dismissed()
        }
    }
    Connections {
        target: root.controller
        enabled: root.awaiting
        function onSheetDismissed() { root.dismissed() }
    }

    Kit.NormalizedCanvas {
        id: canvas
        active: root.bigScreen

        Rectangle {
            id: backdrop
            objectName: "eclipseResumeBackdrop"
            anchors.fill: parent
            color: root.bigScreen ? ThemeInk.voidFill : ThemeInk.scrimDialog

            Shape {
                anchors.fill: parent
                visible: root.bigScreen
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    strokeColor: "transparent"
                    fillGradient: RadialGradient {
                        centerX: canvas.width * 0.78
                        centerY: canvas.height * 0.10
                        centerRadius: canvas.height * 0.78
                        focalX: canvas.width * 0.78
                        focalY: canvas.height * 0.10
                        GradientStop { position: 0.0; color: ThemeInk.glowWeak }
                        GradientStop { position: 1.0; color: "transparent" }
                    }
                    PathRectangle {
                        width: canvas.width
                        height: canvas.height
                    }
                }
                ShapePath {
                    strokeColor: "transparent"
                    fillGradient: RadialGradient {
                        centerX: canvas.width * 0.12
                        centerY: canvas.height * 0.90
                        centerRadius: canvas.height * 0.65
                        focalX: canvas.width * 0.12
                        focalY: canvas.height * 0.90
                        GradientStop { position: 0.0; color: ThemeInk.coronaGlowSoft }
                        GradientStop { position: 1.0; color: "transparent" }
                    }
                    PathRectangle {
                        width: canvas.width
                        height: canvas.height
                    }
                }
            }
        }

        Item {
            id: cardContainer
            objectName: "eclipseResumeCard"
            readonly property real screenPerBoard: root.screenPerBoard
            width: root.bigScreen ? canvas.width : Math.max(320, Math.min(canvas.width - 48, 1160))
            height: root.bigScreen ? canvas.height : Math.max(240, Math.min(canvas.height - 48, 600))
            anchors.centerIn: parent

            Kit.Glow {
                visible: root.desktopMode
                anchors.fill: parent
                radius: 28 * root.u
                color: ThemeInk.shadowHeavy
                blur: 64 * root.u
                offsetY: 18 * root.u
                pixelScale: root.pixelScale
            }

            Rectangle {
                visible: root.desktopMode
                anchors.fill: parent
                radius: 24 * root.u
                color: ThemeInk.voidFill
                border.width: Math.max(1, 1 * root.u)
                border.color: ThemeInk.hairline
                clip: true
            }

            ResumeEclipseDock {
                id: leftDockWrap
                host: root
                x: (root.desktopMode ? 28 : 52) * root.u
                y: (root.desktopMode ? 20 : 48) * root.u
                width: root.dockWidth
                height: root.dockHeight
            }

            ResumeEclipseStage {
                id: viewportColumn
                host: root
                x: leftDockWrap.x + leftDockWrap.width + (root.desktopMode ? 24 : 52) * root.u
                y: (root.desktopMode ? 24 : 58) * root.u
                width: Math.max(200 * root.u, cardContainer.width - x - (root.desktopMode ? 24 : 56) * root.u)
                height: Math.max(160 * root.u, cardContainer.height - y - footer.height - (root.desktopMode ? 18 : 40) * root.u)
            }

            // Grounded full-width bottom bar.
            Rectangle {
                id: footer
                objectName: "eclipseResumeBottomBar"
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                height: Math.max(76 * root.u, 48 / root.canvasUnit)
                color: ThemeInk.surface

                Rectangle {
                    anchors.top: parent.top
                    anchors.left: parent.left
                    anchors.right: parent.right
                    height: Math.max(1, 2 * root.u)
                    color: Kit.Tokens.rule
                }

                HelpModel {
                    id: resumeHelp
                    objectName: "resumeHelp"
                    screen: HelpModel.QuestionBack
                }

                Kit.HelpBar {
                    id: helpBar
                    objectName: "eclipseResumeHelpBar"
                    anchors.left: parent.left
                    anchors.leftMargin: (root.desktopMode ? 28 : 56) * root.u
                    anchors.verticalCenter: parent.verticalCenter
                    controller: root.controller
                    model: resumeHelp
                    family: root.padFamily
                    fitted: true
                    ruled: false
                    color: "transparent"
                    labelColor: ThemeInk.body
                    iconColor: Kit.Tokens.muted
                    leadStyle: Kit.GlyphStyles.Filled
                    leadColor: Kit.Tokens.accent
                    entrySpacing: 34 * root.u
                    glyphGap: 10 * root.u
                    glyphSize: 34 * root.u
                    snapped: false
                    label: Component {
                        CardLine {
                            unit: root.u
                            boardLine: true
                            size: Math.max(21, Math.ceil(13 / root.screenPerBoard))
                        }
                    }
                    glyph: Component {
                        CardGlyph {
                            unit: root.u
                            side: 34
                            ink: ThemeInk.body
                        }
                    }
                }

                CardLine {
                    objectName: "eclipseResumeCounter"
                    anchors.right: parent.right
                    anchors.rightMargin: (root.desktopMode ? 28 : 56) * root.u
                    anchors.verticalCenter: parent.verticalCenter
                    unit: root.u
                    text: Words.positionLine(leftDockWrap.actionList.currentIndex, root.eclipseChoices.length)
                    size: Math.max(21, Math.ceil(13 / root.screenPerBoard))
                    family: Kit.Tokens.faceCode
                    color: ThemeInk.muted
                }
            }
        }
    }
}
