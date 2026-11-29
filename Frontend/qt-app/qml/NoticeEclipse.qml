pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Top-right Eclipse Pilot notice toast with status icon, badge heading, body, and optional X action.
Item {
    id: root
    required property Kit.NoticeModel model
    required property NoticePresenter presenter
    property int padFamily: Kit.Families.Xbox
    property real pixelScale: 1
    readonly property real boardHeight: 1200
    readonly property real unit: Kit.CanvasUnits.designHeight / root.boardHeight
    Connections {
        target: root.model
        function onRaised() { hold.restart() }
    }
    Timer {
        id: hold
        interval: root.model.holdMs
        onTriggered: root.model.expire()
    }
    Kit.Glow {
        objectName: "noticeShadow"
        visible: card.visible
        opacity: card.opacity
        x: card.x
        y: card.y
        width: card.width
        height: card.height
        radius: card.radius
        color: ThemeInk.shadowHeavy
        blur: 36 * root.unit
        spread: 0
        offsetX: 0
        offsetY: 14 * root.unit
        pixelScale: root.pixelScale
    }
    Rectangle {
        id: card
        objectName: "notice"
        property real slide: root.model.shown ? 0 : -14 * root.unit
        readonly property bool twoLines: root.presenter.body.length > 0
        readonly property real maxW: Math.min(620 * root.unit, root.width - 64 * root.unit)
        readonly property real naturalW: 66 * root.unit + Math.max(headingText.implicitWidth, bodyText.visible ? bodyText.implicitWidth : 0) + (actionPill.visible ? actionPill.width + 24 * root.unit : 22 * root.unit)
        x: Math.max(32 * root.unit, root.width - width - 32 * root.unit)
        y: 32 * root.unit + card.slide
        width: Math.max(320 * root.unit, Math.min(card.maxW, card.naturalW))
        height: Math.max(textCol.implicitHeight, actionPill.visible ? actionPill.height : 0, iconBox.height) + 28 * root.unit
        radius: 16 * root.unit
        color: Qt.alpha(Kit.Tokens.surfaceRaised, 0.95)
        border.width: Math.max(1, 1.5 * root.unit)
        border.color: Qt.alpha(ThemeInk.corona, 0.45)
        opacity: root.model.shown ? 1 : 0
        visible: card.opacity > 0
        Accessible.role: Accessible.AlertMessage
        Accessible.name: root.model.words
        Behavior on opacity {
            NumberAnimation {
                duration: root.model.shown ? Kit.Tokens.enterFade : Kit.Tokens.exitFade
                easing.type: root.model.shown ? Kit.Tokens.enterCurve : Kit.Tokens.exitCurve
            }
        }
        Behavior on slide {
            NumberAnimation {
                duration: root.model.shown ? Kit.Tokens.enter : Kit.Tokens.exit
                easing.type: root.model.shown ? Kit.Tokens.enterCurve : Kit.Tokens.exitCurve
            }
        }
        Item {
            id: iconBox
            objectName: "noticeIcon"
            readonly property color ink: ThemeInk.corona
            x: 18 * root.unit
            y: card.twoLines ? 16 * root.unit : (card.height - height) / 2
            width: 24 * root.unit
            height: 24 * root.unit
            Shape {
                width: 24
                height: 24
                scale: parent.width / 24
                transformOrigin: Item.TopLeft
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    fillColor: "transparent"
                    strokeColor: iconBox.ink
                    strokeWidth: 2
                    capStyle: ShapePath.RoundCap
                    joinStyle: ShapePath.RoundJoin
                    PathSvg { path: Marks.path(root.presenter.icon) }
                }
            }
        }
        Column {
            id: textCol
            objectName: "noticeTextCol"
            x: 52 * root.unit
            y: card.twoLines ? 14 * root.unit : (card.height - height) / 2
            width: Math.max(120 * root.unit, (actionPill.visible ? actionPill.x - 14 * root.unit : card.width - 18 * root.unit) - x)
            spacing: 4 * root.unit
            CardLine {
                id: headingText
                objectName: "noticeHeading"
                unit: root.unit
                boardLine: true
                width: textCol.width
                text: root.presenter.heading
                color: ThemeInk.corona
                size: 18
                weight: Font.DemiBold
                wrapMode: Text.WordWrap
            }
            CardLine {
                id: bodyText
                objectName: "noticeBody"
                visible: card.twoLines
                unit: root.unit
                boardLine: true
                width: textCol.width
                text: root.presenter.body
                color: Kit.Tokens.text
                size: 15
                weight: Font.Normal
                wrapMode: Text.WordWrap
            }
        }
        Item {
            id: actionPill
            objectName: "noticeAction"
            visible: root.presenter.hasAction
            x: card.width - 18 * root.unit - width
            y: (card.height - height) / 2
            width: actionGlyph.width + 8 * root.unit + actionText.implicitWidth
            height: Math.max(actionGlyph.height, actionText.implicitHeight)
            CardGlyph {
                id: actionGlyph
                objectName: "noticeActionGlyph"
                unit: root.unit
                x: 0
                y: (actionPill.height - height) / 2
                button: Kit.Pad.Screensaver
                family: root.padFamily
                lead: false
                side: 26
                letterSize: 13
                ring: Kit.Tokens.muted
                ink: ThemeInk.body
            }
            CardLine {
                id: actionText
                objectName: "noticeActionLabel"
                unit: root.unit
                boardLine: true
                x: actionGlyph.width + 8 * root.unit
                y: (actionPill.height - height) / 2
                text: root.presenter.actionLabel
                color: ThemeInk.body
                size: 15
                weight: Font.Medium
            }
            TapHandler {
                onTapped: root.presenter.invokeAction()
            }
        }
    }
}
