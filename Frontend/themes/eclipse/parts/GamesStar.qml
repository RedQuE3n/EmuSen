pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Theme

// Five-point star in a 24-unit box, filled or outlined, shared across Eclipse 2.0 Games views.
Item {
    id: star
    required property real unit
    property real side: 16
    property bool on: true
    property color ink: Tokens.accent
    width: star.side * star.unit
    height: width
    Shape {
        width: 24
        height: 24
        scale: star.width / 24
        transformOrigin: Item.TopLeft
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            fillColor: star.on ? star.ink : "transparent"
            strokeColor: star.ink
            strokeWidth: 1.6
            joinStyle: ShapePath.RoundJoin
            startX: 12
            startY: 2
            PathLine { x: 15.1; y: 8.3 }
            PathLine { x: 22; y: 9.3 }
            PathLine { x: 17; y: 14.1 }
            PathLine { x: 18.2; y: 21 }
            PathLine { x: 12; y: 17.8 }
            PathLine { x: 5.8; y: 21 }
            PathLine { x: 7; y: 14.1 }
            PathLine { x: 2; y: 9.3 }
            PathLine { x: 8.9; y: 8.3 }
            PathLine { x: 12; y: 2 }
        }
    }
}
