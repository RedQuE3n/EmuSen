pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Theme
import "../parts"

// Eclipse 2.0 splash: Totality -> Orbit -> Crest -> Morph -> Home, supporting Moonrise tint and early skip.
ThemeScreen {
    id: screen
    objectName: "splashScreen"
    role: ThemeScreen.Splash
    entersHome: true
    length: 11000
    still: Tokens.reducedMotion
    sound.source: "../sounds/splash.flac"
    NormalizedCanvas {
        id: canvas
        objectName: "splashCanvas"
        Item {
            id: root
            anchors.fill: parent
            readonly property real t: Math.min(1, Math.max(0, Splash.time / screen.length))
            readonly property bool moonrise: Splash.moonrise
            Board {
                id: design
                designHeight: canvas.designHeight
            }
            Ink {
                id: ink
            }
            SplashCorona {
                id: splashCorona
            }
            PlanetInk {
                id: planetPlaces
                place: 0
            }
            readonly property real u: design.unit
            // Shift left from center to crest (0.36..0.58) then morph into Home's disc (0.76..1.00).
            Ease {
                id: shiftLeft
                x1: 0.42
                x2: 0.58
                y2: 1
                progress: (root.t - 0.36) / 0.22
            }
            Ease {
                id: morph
                x1: 0.42
                x2: 0.58
                y2: 1
                progress: (root.t - 0.76) / 0.24
            }
            readonly property real preX: (root.width / root.u) * 0.50 + (492 - (root.width / root.u) * 0.50) * shiftLeft.value
            readonly property real preY: design.height * 0.438
            readonly property real ex: Tokens.reducedMotion ? (root.width / root.u) * 0.50 : preX + (230 - preX) * morph.value
            readonly property real ey: Tokens.reducedMotion ? 300 : preY + (226 - preY) * morph.value
            readonly property real discScale: Tokens.reducedMotion ? 0.80 : 1.0 + ((116 / 210) - 1.0) * morph.value
            readonly property real orbitA: (452 - 94 * shiftLeft.value) * (1.0 + 0.18 * morph.value)
            readonly property real orbitB: (208 - 12 * shiftLeft.value) * (1.0 + 0.18 * morph.value)
            readonly property real innerR: 254 - 14 * shiftLeft.value
            readonly property real tilt: -9
            readonly property real sweepDeg: root.t * (screen.length / 1000) * 72
            readonly property color moonCoronaNear: Qt.rgba(Tokens.border.r, Tokens.border.g, Tokens.border.b, 0.75)
            readonly property color moonCoronaMid: Qt.rgba(Tokens.muted.r, Tokens.muted.g, Tokens.muted.b, 0.42)
            readonly property color moonCoronaFar: Qt.rgba(Tokens.muted.r, Tokens.muted.g, Tokens.muted.b, 0.18)
            readonly property color statusLive: "#45C49E"
            // Cosmos backdrop fading into Home during morph.
            Rectangle {
                objectName: "splashGround"
                anchors.fill: parent
                color: ink.splashGround
                opacity: Tokens.reducedMotion ? 1 : (root.t < 0.74 ? 1 : Math.max(0, 1 - (root.t - 0.74) / 0.16))
            }
            // Seeded starfield.
            Item {
                objectName: "splashStars"
                anchors.fill: parent
                opacity: Tokens.reducedMotion ? 1 : (root.t < 0.08 ? root.t / 0.08 : root.t < 0.72 ? 1 : Math.max(0, 1 - (root.t - 0.72) / 0.16))
                visible: opacity > 0
                Repeater {
                    id: starField
                    model: 110
                    Star {}
                }
                component Star: Rectangle {
                    id: star
                    required property int index
                    readonly property real from: star.index === 0 ? 0x4d6f6f6e : (starField.itemAt(star.index - 1) as Star)?.last ?? 0
                    readonly property real d0: (Math.imul(star.from, 1664525) + 1013904223) >>> 0
                    readonly property real d1: (Math.imul(star.d0, 1664525) + 1013904223) >>> 0
                    readonly property real d2: (Math.imul(star.d1, 1664525) + 1013904223) >>> 0
                    readonly property real last: (Math.imul(star.d2, 1664525) + 1013904223) >>> 0
                    objectName: "splashStar." + star.index
                    x: Math.round(star.d1 / 4294967296 * design.width) * root.u
                    y: Math.round(star.d2 / 4294967296 * design.height) * root.u
                    width: (star.d0 / 4294967296 < 0.85 ? 2 : 3.5) * root.u
                    height: width
                    radius: width / 2
                    color: ink.star
                    opacity: Math.round(100 * (0.25 + star.last / 4294967296 * 0.6)) / 100
                }
            }
            // Top-right controller, battery, and clock status pill.
            Rectangle {
                id: statusPill
                objectName: "splashStatusPill"
                x: parent.width - 96 * root.u - width
                y: 40 * root.u
                height: 42 * root.u
                width: statusRow.implicitWidth + 36 * root.u
                radius: height / 2
                color: ink.glass
                border.width: 1 * root.u
                border.color: Tokens.rule
                opacity: Tokens.reducedMotion ? 1 : (root.t < 0.04 ? 0 : root.t < 0.16 ? (root.t - 0.04) / 0.12 : root.t < 0.74 ? 1 : Math.max(0, 1 - (root.t - 0.74) / 0.11))
                visible: opacity > 0
                Row {
                    id: statusRow
                    anchors.centerIn: parent
                    spacing: 12 * root.u
                    Rectangle {
                        width: 8 * root.u
                        height: 8 * root.u
                        radius: 4 * root.u
                        anchors.verticalCenter: parent.verticalCenter
                        color: root.statusLive
                    }
                    Line {
                        id: statusTxt
                        objectName: "splashStatusText"
                        unit: root.u
                        anchors.verticalCenter: parent.verticalCenter
                        text: Device.controllers > 0 ? Words.statusLine(Device.controllers, Device.shortTime) : Words.splashCaption(Library.consoles.count)
                        color: Tokens.muted
                        size: 14
                        weight: Font.Medium
                    }
                    Rectangle {
                        visible: Device.battery >= 0 || Device.shortTime.length > 0
                        width: 1 * root.u
                        height: 15 * root.u
                        anchors.verticalCenter: parent.verticalCenter
                        color: Tokens.rule
                    }
                    Line {
                        visible: Device.battery >= 0
                        unit: root.u
                        anchors.verticalCenter: parent.verticalCenter
                        text: Words.percent(Device.battery)
                        color: Tokens.text
                        size: 14
                        weight: Font.Medium
                    }
                    Line {
                        visible: Device.controllers === 0 && Device.shortTime.length > 0
                        unit: root.u
                        anchors.verticalCenter: parent.verticalCenter
                        text: Device.shortTime
                        color: Tokens.text
                        size: 14
                        weight: Font.DemiBold
                    }
                }
            }
            // Orbital ring centered at (ex, ey).
            Item {
                id: orbitWrap
                objectName: "splashOrbitWrap"
                x: (root.ex - root.orbitA) * root.u
                y: (root.ey - root.orbitB) * root.u
                width: 2 * root.orbitA * root.u
                height: 2 * root.orbitB * root.u
                rotation: root.tilt
                opacity: Tokens.reducedMotion ? 0 : (root.t < 0.17 ? 0 : root.t < 0.30 ? (root.t - 0.17) / 0.13 : root.t < 0.74 ? 1 : Math.max(0, 1 - (root.t - 0.74) / 0.14))
                visible: opacity > 0
                Shape {
                    objectName: "splashOrbit"
                    anchors.fill: parent
                    preferredRendererType: Shape.CurveRenderer
                    ShapePath {
                        fillColor: "transparent"
                        strokeColor: ink.orbit
                        strokeWidth: 1.5 * root.u
                        PathAngleArc {
                            centerX: orbitWrap.width / 2
                            centerY: orbitWrap.height / 2
                            radiusX: Math.max(1, orbitWrap.width / 2 - 0.75 * root.u)
                            radiusY: Math.max(1, orbitWrap.height / 2 - 0.75 * root.u)
                            startAngle: 0
                            sweepAngle: 360
                        }
                    }
                    ShapePath {
                        fillColor: "transparent"
                        strokeColor: Qt.rgba(ink.orbit.r, ink.orbit.g, ink.orbit.b, 0.4)
                        strokeWidth: 1 * root.u
                        PathAngleArc {
                            centerX: orbitWrap.width / 2
                            centerY: orbitWrap.height / 2
                            radiusX: root.innerR * root.u
                            radiusY: root.innerR * root.u
                            startAngle: 0
                            sweepAngle: 360
                        }
                    }
                }
            }
            component Planet: Item {
                id: planet
                required property int index
                property bool front
                readonly property string key: {
                    const row = Library.cores.data(Library.cores.index(planet.index, 0), 0)
                    return row ? String(row) : ""
                }
                PlanetInk {
                    id: planetInk
                    place: planet.index
                }
                readonly property real theta: (planetInk.angle + root.sweepDeg) * Math.PI / 180
                readonly property real ox: root.orbitA * Math.cos(planet.theta)
                readonly property real oy: -root.orbitB * Math.sin(planet.theta)
                readonly property real turn: root.tilt * Math.PI / 180
                readonly property real cx: root.ex + planet.ox * Math.cos(planet.turn) - planet.oy * Math.sin(planet.turn)
                readonly property real cy: root.ey + planet.ox * Math.sin(planet.turn) + planet.oy * Math.cos(planet.turn)
                readonly property bool inFront: Math.sin(planet.theta) < 0
                readonly property real side: Math.round(planet.inFront ? 26 + 14 * -Math.sin(planet.theta) : 18)
                readonly property color light: planetInk.light
                readonly property color middle: planetInk.middle
                readonly property color shade: planetInk.shade
                readonly property bool flipLeft: planet.ox < -36
                Ease {
                    id: stag
                    x2: 0.58
                    y2: 1
                    progress: (root.t - (0.18 + planet.index * 0.02)) / 0.13
                }
                readonly property real orbitOut: root.t < 0.74 ? 0 : Math.min(1, (root.t - 0.74) / 0.14)
                objectName: "splashPlanet." + planet.index
                visible: !Tokens.reducedMotion && planet.index < planetPlaces.places && planet.inFront === planet.front && planet.opacity > 0
                x: Math.round(planet.cx - planet.side / 2) * root.u
                y: Math.round(planet.cy - planet.side / 2) * root.u
                width: planet.side * root.u
                height: width
                opacity: stag.value * (1 - orbitOut)
                Glow {
                    anchors.fill: parent
                    radius: width / 2
                    color: Qt.rgba(planet.middle.r, planet.middle.g, planet.middle.b, 0.53)
                    blur: 16 * root.u
                    spread: 3 * root.u
                    pixelScale: canvas.unit
                }
                Shape {
                    anchors.fill: parent
                    preferredRendererType: Shape.CurveRenderer
                    ShapePath {
                        strokeWidth: -1
                        fillGradient: RadialGradient {
                            centerX: 0.32 * planet.width
                            centerY: 0.30 * planet.width
                            centerRadius: Math.hypot(0.68, 0.70) * planet.width
                            focalX: 0.32 * planet.width
                            focalY: 0.30 * planet.width
                            focalRadius: 0
                            GradientStop { position: 0; color: planet.light }
                            GradientStop { position: 0.52; color: planet.middle }
                            GradientStop { position: 1; color: planet.shade }
                        }
                        PathAngleArc {
                            centerX: planet.width / 2
                            centerY: planet.width / 2
                            radiusX: planet.width / 2
                            radiusY: planet.width / 2
                            startAngle: 0
                            sweepAngle: 360
                        }
                    }
                }
                Rectangle {
                    id: planetCapsule
                    objectName: "splashPlanetCapsule." + planet.index
                    visible: planet.key.length > 0 && planet.index < planetPlaces.boardPlaces
                    x: planet.flipLeft ? (-width - 10 * root.u) : (planet.width + 10 * root.u)
                    y: (planet.height - height) / 2
                    width: planetCapRow.implicitWidth + 20 * root.u
                    height: 26 * root.u
                    radius: height / 2
                    color: ink.glass
                    border.width: 1 * root.u
                    border.color: Qt.rgba(planet.middle.r, planet.middle.g, planet.middle.b, 0.42)
                    Row {
                        id: planetCapRow
                        anchors.centerIn: parent
                        spacing: 5 * root.u
                        Line {
                            id: planetCapTxt
                            unit: root.u
                            anchors.verticalCenter: parent.verticalCenter
                            text: planet.key
                            color: Tokens.accent
                            size: 12
                            weight: Font.DemiBold
                        }
                        CoreSymbol {
                            objectName: "splashPlanetSymbol." + planet.index
                            anchors.verticalCenter: parent.verticalCenter
                            name: planet.key
                            unit: root.u
                            side: 13
                            fallbackInk: Tokens.accent
                            cut: Tokens.surface
                        }
                    }
                }
            }
            Repeater {
                model: Math.min(Library.cores.count, planetPlaces.places)
                Planet {
                    front: false
                }
            }
            // Sun photosphere (hidden in Moonrise mode).
            Item {
                id: sun
                objectName: "splashSun"
                x: (root.ex - 210) * root.u
                y: (root.ey - 210) * root.u
                width: 420 * root.u
                height: width
                opacity: root.moonrise ? 0 : (root.t < 0.07 ? root.t / 0.07 : root.t < 0.19 ? 1 : Math.max(0, 1 - (root.t - 0.19) / 0.08))
                visible: opacity > 0
                Glow {
                    anchors.fill: parent
                    radius: width / 2
                    color: ink.sunGlow
                    blur: 60 * root.u
                    spread: 16 * root.u
                    pixelScale: canvas.unit
                }
                Rectangle {
                    anchors.fill: parent
                    radius: width / 2
                    color: ink.sun
                }
            }
            // Eclipse anchor group: corona + crossing moon disc morphing into Home.
            Item {
                id: group
                objectName: "splashGroup"
                x: (root.ex - 210) * root.u
                y: (root.ey - 210) * root.u
                width: 420 * root.u
                height: width
                scale: root.discScale
                CoronaDisc {
                    objectName: "splashCorona"
                    anchors.fill: parent
                    fill: "transparent"
                    rim: splashCorona.rim * root.u
                    pixelScale: canvas.unit
                    opacity: Tokens.reducedMotion ? 1 : (root.t < 0.08 ? 0 : root.t < 0.25 ? (root.t - 0.08) / 0.17 : 1)
                    visible: opacity > 0
                    glows: [
                        CoronaGlow {
                            blur: splashCorona.nearBlur * root.u
                            spread: splashCorona.nearSpread * root.u
                            color: root.moonrise ? root.moonCoronaNear : ink.coronaNear
                        },
                        CoronaGlow {
                            blur: splashCorona.middleBlur * root.u
                            spread: splashCorona.middleSpread * root.u
                            color: root.moonrise ? root.moonCoronaMid : ink.coronaMiddle
                        },
                        CoronaGlow {
                            blur: splashCorona.farBlur * root.u
                            spread: splashCorona.farSpread * root.u
                            color: root.moonrise ? root.moonCoronaFar : ink.coronaFar
                        }
                    ]
                }
                Rectangle {
                    id: moon
                    objectName: "splashMoon"
                    anchors.fill: parent
                    radius: width / 2
                    color: ink.splashGround
                    transform: Translate {
                        x: Tokens.reducedMotion ? 0 : (root.t < 0.09 ? (-68 + 58 * (root.t / 0.09)) : root.t < 0.23 ? (-10 + 10 * ((root.t - 0.09) / 0.14)) : 0) * root.u
                        y: Tokens.reducedMotion ? 0 : (root.t < 0.09 ? (-18 + 15 * (root.t / 0.09)) : root.t < 0.23 ? (-3 + 3 * ((root.t - 0.09) / 0.14)) : 0) * root.u
                    }
                }
            }
            // Diamond ring flare (hidden in Moonrise mode).
            Item {
                id: flare
                objectName: "splashFlare"
                x: (root.ex + 135 - 90) * root.u
                y: (root.ey - 135 - 80) * root.u
                width: 180 * root.u
                height: 160 * root.u
                opacity: (root.moonrise || Tokens.reducedMotion) ? 0 : (root.t < 0.46 ? 0 : root.t < 0.58 ? (root.t - 0.46) / 0.12 : root.t < 0.74 ? 1 : Math.max(0, 1 - (root.t - 0.74) / 0.11))
                visible: opacity > 0
                Item {
                    x: 75 * root.u
                    y: 65 * root.u
                    width: 30 * root.u
                    height: width
                    Glow {
                        anchors.fill: parent
                        radius: width / 2
                        color: ink.flareFar
                        blur: 70 * root.u
                        spread: 26 * root.u
                        pixelScale: canvas.unit
                    }
                    Glow {
                        anchors.fill: parent
                        radius: width / 2
                        color: ink.flareNear
                        blur: 22 * root.u
                        spread: 10 * root.u
                        pixelScale: canvas.unit
                    }
                    Rectangle {
                        anchors.fill: parent
                        radius: width / 2
                        color: ink.flare
                    }
                }
                Rectangle {
                    y: 78 * root.u
                    width: 180 * root.u
                    height: 4 * root.u
                    radius: 2 * root.u
                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0; color: ink.flareClear }
                        GradientStop { position: 0.5; color: ink.flareAcross }
                        GradientStop { position: 1; color: ink.flareClear }
                    }
                }
                Rectangle {
                    x: 88 * root.u
                    width: 4 * root.u
                    height: 160 * root.u
                    radius: 2 * root.u
                    gradient: Gradient {
                        GradientStop { position: 0; color: ink.flareClear }
                        GradientStop { position: 0.5; color: ink.flareDown }
                        GradientStop { position: 1; color: ink.flareClear }
                    }
                }
            }
            Repeater {
                model: Math.min(Library.cores.count, planetPlaces.places)
                Planet {
                    front: true
                }
            }
            // Right-side brand lockup emerging at the crest phase (0.36..0.85).
            Item {
                id: words
                objectName: "splashLockup"
                x: Tokens.reducedMotion ? (parent.width - width) / 2 : (840 + 40 * (1 - shiftLeft.value)) * root.u
                y: Tokens.reducedMotion ? 570 * root.u : (root.ey - 176) * root.u
                width: 860 * root.u
                height: 390 * root.u
                opacity: Tokens.reducedMotion ? 1 : (root.t < 0.36 ? 0 : root.t < 0.54 ? (root.t - 0.36) / 0.18 : root.t < 0.74 ? 1 : Math.max(0, 1 - (root.t - 0.74) / 0.11))
                visible: opacity > 0
                Rectangle {
                    id: lockupBadge
                    objectName: "splashLockupBadge"
                    x: Tokens.reducedMotion ? (parent.width - width) / 2 : 0
                    y: 0
                    width: lockupBadgeRow.implicitWidth + 32 * root.u
                    height: 34 * root.u
                    radius: height / 2
                    color: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 0.09)
                    border.width: 1 * root.u
                    border.color: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 0.26)
                    Row {
                        id: lockupBadgeRow
                        anchors.centerIn: parent
                        spacing: 10 * root.u
                        Rectangle {
                            width: 8 * root.u
                            height: 8 * root.u
                            radius: 4 * root.u
                            anchors.verticalCenter: parent.verticalCenter
                            color: Tokens.accent
                        }
                        Line {
                            unit: root.u
                            anchors.verticalCenter: parent.verticalCenter
                            text: Words.desktopBigPictureBadge
                            capitalization: Font.AllUppercase
                            color: Tokens.accent
                            size: 13
                            weight: Font.DemiBold
                            spacing: 0.14 * 13
                        }
                    }
                }
                Line {
                    id: wordmark
                    objectName: "splashWordmark"
                    unit: root.u
                    boardLine: true
                    boardLineHeight: 104
                    x: Tokens.reducedMotion ? (parent.width - width) / 2 : 0
                    y: lockupBadge.y + lockupBadge.height + 18 * root.u
                    text: Words.title
                    color: ink.splashWordmark
                    size: 104
                    weight: Tokens.weightWordmark
                    spacing: 0.06 * 104
                }
                Rectangle {
                    id: rule
                    objectName: "splashRule"
                    x: Tokens.reducedMotion ? (parent.width - width) / 2 : 0
                    y: wordmark.y + wordmark.height + 20 * root.u
                    width: 360 * root.u
                    height: 2 * root.u
                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0; color: root.moonrise ? Tokens.border : ink.rule }
                        GradientStop { position: 1; color: ink.ruleClear }
                    }
                }
                Line {
                    id: countsLine
                    objectName: "splashCounts"
                    unit: root.u
                    boardLine: true
                    x: Tokens.reducedMotion ? (parent.width - width) / 2 : 0
                    y: rule.y + rule.height + 16 * root.u
                    text: Words.splashCounts(Library.gameCount, Library.cores.count)
                    color: ink.splashCounts
                    size: 20
                    spacing: 0.14 * 20
                }
                Row {
                    id: telemetryRow
                    objectName: "splashTelemetry"
                    x: Tokens.reducedMotion ? (parent.width - width) / 2 : 0
                    y: countsLine.y + countsLine.height + 20 * root.u
                    spacing: 14 * root.u
                    component TelemetryCard: Rectangle {
                        id: card
                        required property string valueText
                        required property string labelText
                        width: Math.max(160 * root.u, cardCol.implicitWidth + 32 * root.u)
                        height: 68 * root.u
                        radius: 14 * root.u
                        color: ink.glass
                        border.width: 1 * root.u
                        border.color: ink.plateEdge
                        Column {
                            id: cardCol
                            x: 16 * root.u
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 4 * root.u
                            Line {
                                unit: root.u
                                text: card.valueText
                                color: ink.splashWordmark
                                size: 22
                                weight: Font.Bold
                            }
                            Line {
                                unit: root.u
                                text: card.labelText
                                color: Tokens.muted
                                size: 12
                                weight: Font.Medium
                            }
                        }
                    }
                    TelemetryCard {
                        objectName: "splashTelemetryGames"
                        valueText: Words.count(Library.gameCount)
                        labelText: Words.gamesHeading
                    }
                    TelemetryCard {
                        objectName: "splashTelemetryConsoles"
                        valueText: Words.count(Library.consoles.count)
                        labelText: Words.desktopConsolesHeading
                    }
                    TelemetryCard {
                        objectName: "splashTelemetryCores"
                        valueText: Words.count(Library.cores.count)
                        labelText: Words.desktopFactCore
                    }
                }
                Rectangle {
                    id: enterPill
                    objectName: "splashEnterHome"
                    x: Tokens.reducedMotion ? (parent.width - width) / 2 : 0
                    y: telemetryRow.y + telemetryRow.height + 20 * root.u
                    height: 46 * root.u
                    width: enterRow.implicitWidth + 34 * root.u
                    radius: height / 2
                    color: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 0.10)
                    border.width: 1 * root.u
                    border.color: Qt.rgba(Tokens.accent.r, Tokens.accent.g, Tokens.accent.b, 0.35)
                    TapHandler {
                        onTapped: Actions.skipSplash()
                    }
                    Row {
                        id: enterRow
                        anchors.centerIn: parent
                        spacing: 10 * root.u
                        Glyph {
                            objectName: "splashEnterGlyph"
                            unit: root.u
                            button: PadGlyph.Accept
                            family: Device.family
                            lead: true
                            side: 24
                            anchors.verticalCenter: parent.verticalCenter
                        }
                        Line {
                            unit: root.u
                            text: Words.continueEntry
                            color: ink.splashWordmark
                            size: 16
                            weight: Font.DemiBold
                            anchors.verticalCenter: parent.verticalCenter
                        }
                    }
                }
            }
            // Interactive Skip affordance calling Actions.skipSplash().
            Rectangle {
                id: skipPill
                objectName: "splashSkip"
                visible: !Tokens.reducedMotion && root.t < 0.85
                x: parent.width - 96 * root.u - width
                y: parent.height - 64 * root.u - height
                height: 44 * root.u
                width: skipRow.implicitWidth + 32 * root.u
                radius: height / 2
                color: ink.glass
                border.width: 1 * root.u
                border.color: Tokens.border
                TapHandler {
                    onTapped: Actions.skipSplash()
                }
                Row {
                    id: skipRow
                    anchors.centerIn: parent
                    spacing: 8 * root.u
                    Glyph {
                        objectName: "splashSkipGlyph"
                        unit: root.u
                        button: PadGlyph.Accept
                        family: Device.family
                        lead: true
                        side: 24
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    Line {
                        unit: root.u
                        text: Words.continueEntry
                        color: Tokens.text
                        size: 16
                        anchors.verticalCenter: parent.verticalCenter
                    }
                }
            }
        }
    }
}
