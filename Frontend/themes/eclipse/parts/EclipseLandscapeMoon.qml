pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes

// Upper-left eclipsed moon (cx=230, cy=226, r=116) with multi-ring corona bloom and diamond glint.
Item {
    id: moonGroup
    objectName: "moonGroup"
    required property real unit
    required property bool isLight
    required property real moonX
    required property real moonY
    required property real moonR
    required property color coronaCore
    required property color coronaMid
    required property color coronaOuter
    required property color coronaEdge
    required property color moonHi
    required property color moonMid
    required property color moonCore
    readonly property color rimColor: moonGroup.coronaMid
    readonly property bool backdrop: true
    readonly property real diamondX: moonGroup.moonX + Math.round(moonGroup.moonR * Math.cos(-44 * Math.PI / 180))
    readonly property real diamondY: moonGroup.moonY + Math.round(moonGroup.moonR * Math.sin(-44 * Math.PI / 180))

    x: (moonGroup.moonX - 450) * moonGroup.unit
    y: (moonGroup.moonY - 450) * moonGroup.unit
    width: 900 * moonGroup.unit
    height: 900 * moonGroup.unit

    component RadialBloom: Item {
        id: bloom
        required property real cx
        required property real cy
        required property real rx
        property real ry: rx
        required property color innerColor
        required property color midColor
        property real midStop: 0.50
        property color outerColor: "transparent"
        property real outerStop: 1.0
        x: bloom.cx - bloom.rx
        y: bloom.cy - bloom.rx
        width: 2 * bloom.rx
        height: 2 * bloom.rx
        Shape {
            anchors.fill: parent
            preferredRendererType: Shape.CurveRenderer
            transform: Scale {
                origin.x: bloom.rx
                origin.y: bloom.rx
                yScale: bloom.rx > 0 ? bloom.ry / bloom.rx : 1
            }
            ShapePath {
                strokeWidth: -1
                fillGradient: RadialGradient {
                    centerX: bloom.rx
                    centerY: bloom.rx
                    centerRadius: bloom.rx
                    focalX: centerX
                    focalY: centerY
                    focalRadius: 0
                    GradientStop { position: 0.0; color: bloom.innerColor }
                    GradientStop { position: bloom.midStop; color: bloom.midColor }
                    GradientStop { position: bloom.outerStop; color: bloom.outerColor }
                    GradientStop { position: 1.0; color: "transparent" }
                }
                PathAngleArc {
                    centerX: bloom.rx
                    centerY: bloom.rx
                    radiusX: bloom.rx
                    radiusY: bloom.rx
                    startAngle: 0
                    sweepAngle: 360
                }
            }
        }
    }

    // Outer 450-radius corona halo.
    RadialBloom {
        cx: 450 * moonGroup.unit
        cy: 450 * moonGroup.unit
        rx: 450 * moonGroup.unit
        innerColor: Qt.rgba(moonGroup.coronaMid.r, moonGroup.coronaMid.g, moonGroup.coronaMid.b, moonGroup.isLight ? 0.32 : 0.28)
        midStop: 0.36
        midColor: Qt.rgba(moonGroup.coronaOuter.r, moonGroup.coronaOuter.g, moonGroup.coronaOuter.b, moonGroup.isLight ? 0.20 : 0.16)
        outerStop: 0.68
        outerColor: Qt.rgba(moonGroup.coronaEdge.r, moonGroup.coronaEdge.g, moonGroup.coronaEdge.b, 0.05)
    }

    // Angled elliptical corona streamers.
    RadialBloom {
        cx: 450 * moonGroup.unit
        cy: 450 * moonGroup.unit
        rx: 295 * moonGroup.unit
        ry: 152 * moonGroup.unit
        rotation: -24
        opacity: 0.34
        innerColor: Qt.rgba(moonGroup.coronaCore.r, moonGroup.coronaCore.g, moonGroup.coronaCore.b, moonGroup.isLight ? 0.58 : 0.54)
        midStop: 0.46
        midColor: Qt.rgba(moonGroup.coronaMid.r, moonGroup.coronaMid.g, moonGroup.coronaMid.b, moonGroup.isLight ? 0.36 : 0.34)
        outerStop: 0.74
        outerColor: Qt.rgba(moonGroup.coronaOuter.r, moonGroup.coronaOuter.g, moonGroup.coronaOuter.b, 0.11)
    }
    RadialBloom {
        cx: 450 * moonGroup.unit
        cy: 450 * moonGroup.unit
        rx: 240 * moonGroup.unit
        ry: 132 * moonGroup.unit
        rotation: 15
        opacity: 0.26
        innerColor: Qt.rgba(moonGroup.coronaCore.r, moonGroup.coronaCore.g, moonGroup.coronaCore.b, moonGroup.isLight ? 0.58 : 0.54)
        midStop: 0.46
        midColor: Qt.rgba(moonGroup.coronaMid.r, moonGroup.coronaMid.g, moonGroup.coronaMid.b, moonGroup.isLight ? 0.36 : 0.34)
        outerStop: 0.74
        outerColor: Qt.rgba(moonGroup.coronaOuter.r, moonGroup.coronaOuter.g, moonGroup.coronaOuter.b, 0.11)
    }

    // Mid 275-radius corona halo.
    RadialBloom {
        cx: 450 * moonGroup.unit
        cy: 450 * moonGroup.unit
        rx: 275 * moonGroup.unit
        innerColor: Qt.rgba(moonGroup.coronaCore.r, moonGroup.coronaCore.g, moonGroup.coronaCore.b, moonGroup.isLight ? 0.58 : 0.54)
        midStop: 0.46
        midColor: Qt.rgba(moonGroup.coronaMid.r, moonGroup.coronaMid.g, moonGroup.coronaMid.b, moonGroup.isLight ? 0.36 : 0.34)
        outerStop: 0.74
        outerColor: Qt.rgba(moonGroup.coronaOuter.r, moonGroup.coronaOuter.g, moonGroup.coronaOuter.b, 0.11)
    }

    // Inner 165-radius incandescent limb bloom.
    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeWidth: -1
            fillGradient: RadialGradient {
                centerX: 450 * moonGroup.unit
                centerY: 450 * moonGroup.unit
                centerRadius: 165 * moonGroup.unit
                focalX: centerX
                focalY: centerY
                focalRadius: 0
                GradientStop { position: 0.00; color: Qt.rgba(1, 253 / 255, 248 / 255, moonGroup.isLight ? 0.84 : 0.78) }
                GradientStop { position: 0.68; color: Qt.rgba(1, 253 / 255, 248 / 255, moonGroup.isLight ? 0.84 : 0.78) }
                GradientStop { position: 0.82; color: Qt.rgba(moonGroup.coronaCore.r, moonGroup.coronaCore.g, moonGroup.coronaCore.b, 0.48) }
                GradientStop { position: 1.0; color: "transparent" }
            }
            PathAngleArc {
                centerX: 450 * moonGroup.unit
                centerY: 450 * moonGroup.unit
                radiusX: 165 * moonGroup.unit
                radiusY: 165 * moonGroup.unit
                startAngle: 0
                sweepAngle: 360
            }
        }
    }

    // Offset solar crescent glow peeking behind lunar limb.
    Rectangle {
        x: (450 + 3.8 - (moonGroup.moonR + 1.5)) * moonGroup.unit
        y: (450 - 3.2 - (moonGroup.moonR + 1.5)) * moonGroup.unit
        width: 2 * (moonGroup.moonR + 1.5) * moonGroup.unit
        height: width
        radius: width / 2
        color: "#FFF9F0"
        opacity: 0.94
    }

    // Crisp corona rim ring.
    Rectangle {
        x: (450 - (moonGroup.moonR + 1.2)) * moonGroup.unit
        y: (450 - (moonGroup.moonR + 1.2)) * moonGroup.unit
        width: 2 * (moonGroup.moonR + 1.2) * moonGroup.unit
        height: width
        radius: width / 2
        color: "transparent"
        border.color: moonGroup.coronaMid
        border.width: 2.2 * moonGroup.unit
        opacity: 0.88
    }

    // Dark occulted lunar disc with radial highlight at (68%, 34%, r=72%) and subtle maria.
    Item {
        id: moonDisc
        readonly property real rad: (moonGroup.moonR - 1) * moonGroup.unit
        x: (450 - (moonGroup.moonR - 1)) * moonGroup.unit
        y: (450 - (moonGroup.moonR - 1)) * moonGroup.unit
        width: 2 * moonDisc.rad
        height: width
        Shape {
            anchors.fill: parent
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                strokeWidth: -1
                fillGradient: RadialGradient {
                    centerX: 0.68 * moonDisc.width
                    centerY: 0.34 * moonDisc.height
                    centerRadius: 0.72 * moonDisc.width
                    focalX: centerX
                    focalY: centerY
                    focalRadius: 0
                    GradientStop { position: 0.00; color: moonGroup.moonHi }
                    GradientStop { position: 0.56; color: moonGroup.moonMid }
                    GradientStop { position: 1.00; color: moonGroup.moonCore }
                }
                PathAngleArc {
                    centerX: moonDisc.rad
                    centerY: moonDisc.rad
                    radiusX: moonDisc.rad
                    radiusY: moonDisc.rad
                    startAngle: 0
                    sweepAngle: 360
                }
            }
        }
        Item {
            anchors.fill: parent
            opacity: 0.18
            Rectangle {
                x: moonDisc.rad - 76 * moonGroup.unit
                y: moonDisc.rad - 62 * moonGroup.unit
                width: 88 * moonGroup.unit
                height: width
                radius: width / 2
                color: moonGroup.moonCore
            }
            Rectangle {
                x: moonDisc.rad - 24 * moonGroup.unit
                y: moonDisc.rad - 16 * moonGroup.unit
                width: 104 * moonGroup.unit
                height: width
                radius: width / 2
                color: moonGroup.moonCore
            }
            Rectangle {
                x: moonDisc.rad - 42 * moonGroup.unit
                y: moonDisc.rad + 18 * moonGroup.unit
                width: 48 * moonGroup.unit
                height: width
                radius: width / 2
                color: moonGroup.moonHi
            }
        }
    }

    // Diamond-ring highlight glint along upper-right -44 deg rim.
    Item {
        x: (450 + moonGroup.diamondX - moonGroup.moonX - 72) * moonGroup.unit
        y: (450 + moonGroup.diamondY - moonGroup.moonY - 52) * moonGroup.unit
        width: 144 * moonGroup.unit
        height: 104 * moonGroup.unit
        opacity: 0.92
        Shape {
            anchors.fill: parent
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                strokeWidth: -1
                fillGradient: RadialGradient {
                    centerX: 72 * moonGroup.unit
                    centerY: 52 * moonGroup.unit
                    centerRadius: 48 * moonGroup.unit
                    focalX: centerX
                    focalY: centerY
                    focalRadius: 0
                    GradientStop { position: 0.0; color: Qt.rgba(1, 1, 1, 0.96) }
                    GradientStop { position: 0.28; color: Qt.rgba(moonGroup.coronaCore.r, moonGroup.coronaCore.g, moonGroup.coronaCore.b, 0.60) }
                    GradientStop { position: 1.0; color: "transparent" }
                }
                PathAngleArc {
                    centerX: 72 * moonGroup.unit
                    centerY: 52 * moonGroup.unit
                    radiusX: 48 * moonGroup.unit
                    radiusY: 48 * moonGroup.unit
                    startAngle: 0
                    sweepAngle: 360
                }
            }
        }
        Rectangle {
            y: 50.9 * moonGroup.unit
            width: 144 * moonGroup.unit
            height: 2.2 * moonGroup.unit
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0.0; color: "transparent" }
                GradientStop { position: 0.5; color: Qt.rgba(1, 1, 1, 0.92) }
                GradientStop { position: 1.0; color: "transparent" }
            }
        }
        Rectangle {
            x: 70.9 * moonGroup.unit
            width: 2.2 * moonGroup.unit
            height: 104 * moonGroup.unit
            gradient: Gradient {
                GradientStop { position: 0.0; color: "transparent" }
                GradientStop { position: 0.5; color: Qt.rgba(1, 1, 1, 0.90) }
                GradientStop { position: 1.0; color: "transparent" }
            }
        }
        Rectangle {
            x: 67.8 * moonGroup.unit
            y: 47.8 * moonGroup.unit
            width: 8.4 * moonGroup.unit
            height: 8.4 * moonGroup.unit
            radius: 4.2 * moonGroup.unit
            color: "#FFFFFF"
        }
    }
}
