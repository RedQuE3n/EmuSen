pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Models

// Libretro badge mark used for consoles and cores without a planet emblem.
Item {
    id: mark
    required property real unit
    required property real side
    required property color light
    required property color dark

    width: mark.side * mark.unit
    height: mark.side * mark.unit

    Shape {
        width: 11
        height: 11
        scale: (mark.side * mark.unit) / 11
        transformOrigin: Item.TopLeft
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            fillColor: mark.light
            strokeColor: "transparent"
            PathSvg { path: Marks.badge }
        }
        ShapePath {
            fillColor: mark.dark
            strokeColor: "transparent"
            PathSvg { path: Marks.alien }
        }
    }
}
