pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Kit as Kit
import EmuSen.App

// Eclipse limb arc with rim and glow layered behind screen content.
Item {
    id: root
    required property real unit
    required property real pixelScale
    readonly property bool backdrop: true

    component LimbArc: Shape {
        id: arc
        property color fill: "transparent"
        readonly property color paint: arc.fill
        readonly property bool backdrop: true
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            fillColor: arc.fill
            strokeColor: "transparent"
            startX: 0
            startY: arc.height / 2
            PathArc {
                x: arc.width
                y: arc.height / 2
                radiusX: arc.width / 2
                radiusY: arc.height / 2
                useLargeArc: true
                direction: PathArc.Counterclockwise
            }
            PathArc {
                x: 0
                y: arc.height / 2
                radiusX: arc.width / 2
                radiusY: arc.height / 2
                useLargeArc: true
                direction: PathArc.Counterclockwise
            }
        }
    }

    Kit.Glow {
        objectName: "eclipseLimbGlow"
        x: (-1620 - 6) * root.unit
        y: (-700 - 6) * root.unit
        width: (2000 + 12) * root.unit
        height: (2600 + 12) * root.unit
        radius: (1000 + 6) * root.unit
        color: ThemeInk.limbGlow
        opacity: 0.35
        blur: 20 * root.unit
        spread: 0
        pixelScale: root.pixelScale
    }

    LimbArc {
        objectName: "eclipseLimbRim"
        x: (-1620 - 2) * root.unit
        y: (-700 - 2) * root.unit
        width: (2000 + 4) * root.unit
        height: (2600 + 4) * root.unit
        fill: ThemeInk.limbRim
    }

    LimbArc {
        objectName: "eclipseLimb"
        x: -1620 * root.unit
        y: -700 * root.unit
        width: 2000 * root.unit
        height: 2600 * root.unit
        fill: ThemeInk.limbFill
    }
}
