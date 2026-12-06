pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Theme

// Centre cover monolith for Eclipse 2.0 Games: console header, natural-shape cover art, badges, glass foot with stars, core, and favourite button.
Item {
    id: coverCard
    objectName: "gamesCoverMonolith"
    required property real unit
    required property real pixelScale
    required property var controller
    required property bool isLight
    required property var focusedCell
    required property string focusedYear
    required property bool focusedPaused
    required property string gameEngine
    required property bool gameLibretro
    required property color systemGlow
    required property color gameSystemGlow
    required property color gameCoreInk
    required property color coronaInk
    required property color successInk
    required property color roseBg
    required property color pane
    required property real artW
    required property real artH
    required property real coverHeadH
    required property real coverFootH
    required property Item listCellsItem
    required property Item searchItem
    readonly property alias coverSphereItem: coverSphere
    readonly property alias favBtnItem: favBadgeBtn

    Ink {
        id: ink
    }

    Glow {
        visible: !coverCard.isLight
        anchors.fill: parent
        radius: 26 * coverCard.unit
        color: Qt.rgba(0, 0, 0, 0.72)
        blur: 64 * coverCard.unit
        offsetY: 28 * coverCard.unit
        pixelScale: coverCard.pixelScale
    }
    Glow {
        objectName: "gamesCoverGlow"
        readonly property color paint: coverCard.systemGlow
        anchors.fill: parent
        radius: 26 * coverCard.unit
        color: Qt.rgba(coverCard.systemGlow.r, coverCard.systemGlow.g, coverCard.systemGlow.b, coverCard.isLight ? 0.34 : 0.46)
        blur: 48 * coverCard.unit
        spread: 5 * coverCard.unit
        pixelScale: coverCard.pixelScale
    }
    Rectangle {
        visible: !coverCard.isLight
        anchors.fill: parent
        anchors.margins: -6 * coverCard.unit
        radius: 32 * coverCard.unit
        color: Qt.rgba(246 / 255, 231 / 255, 216 / 255, 0.14)
    }
    Rectangle {
        anchors.fill: parent
        radius: 26 * coverCard.unit
        color: coverCard.isLight ? coverCard.pane : Qt.rgba(9 / 255, 11 / 255, 20 / 255, 0.90)
        border.width: 2.5 * coverCard.unit
        border.color: Tokens.coronaColor
    }
    Item {
        id: coverHead
        objectName: "gamesConsole"
        readonly property string tagText: coverCard.focusedCell ? coverCard.focusedCell.consoleName : ""
        x: 2.5 * coverCard.unit
        y: 2.5 * coverCard.unit
        width: parent.width - 5 * coverCard.unit
        height: coverCard.coverHeadH - 2.5 * coverCard.unit
        Line {
            objectName: "gamesConsoleWords"
            unit: coverCard.unit
            x: 14 * coverCard.unit
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - 28 * coverCard.unit
            elide: Text.ElideRight
            text: coverHead.tagText
            capitalization: Font.AllUppercase
            color: coverCard.coronaInk
            size: 11
            weight: Font.Bold
            spacing: 0.14 * 11
        }
        Rectangle {
            objectName: "gamesConsoleBand"
            y: parent.height - height
            width: parent.width
            height: 2 * coverCard.unit
            color: coverCard.systemGlow
        }
    }
    RoundPicture {
        id: coverArt
        objectName: "gamesCoverArt"
        x: (parent.width - width) / 2
        y: coverCard.coverHeadH
        width: coverCard.artW
        height: coverCard.artH
        radius: 0
        crop: false
        pixelScale: coverCard.pixelScale
        source: coverCard.focusedCell ? coverCard.focusedCell.cover : ""
    }
    // No cover: the game's core's planet in the cover's place; its tint is the game's system glow.
    PlanetSphere {
        id: coverSphere
        visible: coverCard.focusedCell !== null && coverCard.focusedCell.cover.length === 0
        unit: coverCard.unit
        planet: -2
        engine: coverCard.gameEngine
        libretro: coverCard.gameLibretro
        side: 72
        pixelScale: coverCard.pixelScale
        x: coverArt.x + (coverArt.width - width) / 2
        y: coverArt.y + (coverArt.height - height) / 2
    }
    Row {
        objectName: "gamesCoverBadges"
        x: 14 * coverCard.unit
        y: coverArt.y + coverArt.height - height - 12 * coverCard.unit
        width: parent.width - 28 * coverCard.unit
        spacing: 8 * coverCard.unit
        Rectangle {
            objectName: "gamesCoverState"
            visible: coverCard.focusedPaused || (coverCard.focusedCell !== null && coverCard.focusedCell.statesCount > 0)
            width: coverStateRow.implicitWidth + 20 * coverCard.unit
            height: 28 * coverCard.unit
            radius: height / 2
            color: ink.glass
            border.width: 1 * coverCard.unit
            border.color: coverCard.isLight ? ink.plateEdge : Qt.rgba(1, 1, 1, 0.16)
            Row {
                id: coverStateRow
                anchors.centerIn: parent
                spacing: 7 * coverCard.unit
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 7 * coverCard.unit
                    height: width
                    radius: width / 2
                    color: coverCard.focusedPaused ? Tokens.attention : coverCard.successInk
                }
                Line {
                    unit: coverCard.unit
                    anchors.verticalCenter: parent.verticalCenter
                    text: Words.line([coverCard.focusedPaused ? Words.desktopPausedStatus : "", coverCard.focusedCell && coverCard.focusedCell.statesCount > 0 ? Words.line([Words.count(coverCard.focusedCell.statesCount), Words.desktopStripStates]) : ""])
                    color: Tokens.textStrong
                    size: 12
                    weight: Font.DemiBold
                }
            }
        }
        Rectangle {
            objectName: "gamesCoverFavourite"
            visible: coverCard.focusedCell !== null && coverCard.focusedCell.favourite
            width: coverFavRow.implicitWidth + 20 * coverCard.unit
            height: 28 * coverCard.unit
            radius: height / 2
            color: ink.glass
            border.width: 1 * coverCard.unit
            border.color: coverCard.isLight ? ink.plateEdge : Qt.rgba(246 / 255, 231 / 255, 216 / 255, 0.40)
            Row {
                id: coverFavRow
                anchors.centerIn: parent
                spacing: 6 * coverCard.unit
                GamesStar {
                    unit: coverCard.unit
                    side: 13
                    anchors.verticalCenter: parent.verticalCenter
                    ink: Tokens.accent
                }
                Line {
                    unit: coverCard.unit
                    anchors.verticalCenter: parent.verticalCenter
                    text: Words.desktopUnfavouriteLabel
                    color: coverCard.coronaInk
                    size: 12
                    weight: Font.DemiBold
                }
            }
        }
    }
    // The glass foot: the title, its stars and core, and the favourite button.
    Item {
        id: coverFoot
        x: 0
        y: coverCard.coverHeadH + coverCard.artH
        width: parent.width
        height: coverCard.coverFootH
        clip: true
        // Dark glass, its bottom corners the card's, lit from below in the system's glow (games-v2-b .b-foot, .b-foot-hue).
        Rectangle {
            readonly property bool backdrop: true
            x: 2.5 * coverCard.unit
            y: -radius
            width: parent.width - 5 * coverCard.unit
            height: parent.height + radius - 2.5 * coverCard.unit
            radius: 23.5 * coverCard.unit
            gradient: Gradient {
                GradientStop { position: 0.0; color: coverCard.isLight ? coverCard.pane : Qt.rgba(16 / 255, 19 / 255, 32 / 255, 0.96) }
                GradientStop { position: 1.0; color: coverCard.isLight ? coverCard.pane : Qt.rgba(8 / 255, 10 / 255, 18 / 255, 0.98) }
            }
        }
        Shape {
            id: footHue
            objectName: "gamesCoverFootHue"
            readonly property bool backdrop: true
            readonly property color paint: coverCard.systemGlow
            x: -0.2 * parent.width
            y: parent.height - 70 * coverCard.unit
            width: 1.4 * parent.width
            height: width
            transform: Scale { yScale: 160 * coverCard.unit / Math.max(1, footHue.width) }
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                strokeWidth: -1
                fillGradient: RadialGradient {
                    centerX: footHue.width / 2
                    centerY: footHue.width / 2
                    centerRadius: footHue.width / 2
                    focalX: footHue.width / 2
                    focalY: footHue.width / 2
                    focalRadius: 0
                    GradientStop { position: 0.0; color: Qt.rgba(footHue.paint.r, footHue.paint.g, footHue.paint.b, coverCard.isLight ? 0.18 : 0.30) }
                    GradientStop { position: 0.55; color: Qt.rgba(footHue.paint.r, footHue.paint.g, footHue.paint.b, coverCard.isLight ? 0.06 : 0.12) }
                    GradientStop { position: 1.0; color: Qt.rgba(footHue.paint.r, footHue.paint.g, footHue.paint.b, 0) }
                }
                PathAngleArc {
                    centerX: footHue.width / 2
                    centerY: footHue.width / 2
                    radiusX: footHue.width / 2
                    radiusY: footHue.width / 2
                    startAngle: 0
                    sweepAngle: 360
                }
            }
        }
        Rectangle {
            x: 2.5 * coverCard.unit
            width: parent.width - 5 * coverCard.unit
            height: 1 * coverCard.unit
            color: coverCard.isLight ? ink.plateEdge : Qt.rgba(246 / 255, 231 / 255, 216 / 255, 0.18)
        }
        Line {
            id: coverEyebrow
            unit: coverCard.unit
            x: 20 * coverCard.unit
            y: 18 * coverCard.unit
            width: parent.width - 40 * coverCard.unit
            elide: Text.ElideRight
            text: Words.line([coverCard.focusedCell ? coverCard.focusedCell.consoleName : "", coverCard.focusedYear])
            capitalization: Font.AllUppercase
            color: coverCard.isLight ? Tokens.muted : ink.rose
            size: 11
            weight: Font.Bold
            spacing: 0.14 * 11
        }
        Line {
            id: titleWords
            objectName: "gamesTitle"
            unit: coverCard.unit
            x: 20 * coverCard.unit
            y: 40 * coverCard.unit
            width: parent.width - x - (coverCore.visible ? coverCore.width + 12 * coverCard.unit : 0) - 20 * coverCard.unit
            text: coverCard.focusedCell ? coverCard.focusedCell.title : ""
            elide: Text.ElideRight
            color: Tokens.textStrong
            size: 28
            weight: Font.Bold
        }
        Rectangle {
            id: coverCore
            objectName: "gamesCoverCore"
            visible: coverCard.gameEngine.length > 0
            x: parent.width - width - 20 * coverCard.unit
            y: titleWords.y + (titleWords.height - height) / 2
            width: coverCoreRow.implicitWidth + 18 * coverCard.unit
            height: 24 * coverCard.unit
            radius: height / 2
            color: Qt.rgba(coverCard.gameSystemGlow.r, coverCard.gameSystemGlow.g, coverCard.gameSystemGlow.b, 0.16)
            border.width: 1 * coverCard.unit
            border.color: Qt.rgba(coverCard.gameSystemGlow.r, coverCard.gameSystemGlow.g, coverCard.gameSystemGlow.b, 0.50)
            Row {
                id: coverCoreRow
                anchors.centerIn: parent
                spacing: 5 * coverCard.unit
                Line {
                    id: coverCoreWords
                    unit: coverCard.unit
                    anchors.verticalCenter: parent.verticalCenter
                    text: coverCard.gameEngine
                    color: coverCard.gameCoreInk
                    size: 12
                    weight: Font.Bold
                }
                CoreSymbol {
                    objectName: "gamesCoverCoreSymbol"
                    anchors.verticalCenter: parent.verticalCenter
                    name: coverCard.gameEngine
                    libretro: coverCard.gameLibretro
                    unit: coverCard.unit
                    side: 13
                    fallbackInk: coverCard.gameCoreInk
                    cut: Tokens.surface
                }
            }
        }
        Row {
            id: coverStars
            objectName: "gamesStars"
            x: 20 * coverCard.unit
            y: 96 * coverCard.unit
            spacing: 4 * coverCard.unit
            Repeater {
                model: 5
                GamesStar {
                    required property int index
                    unit: coverCard.unit
                    side: 16
                    y: (coverStars.height - height) / 2
                    on: coverCard.focusedCell !== null && coverCard.focusedCell.rating * 5 >= index + 0.5
                    ink: Tokens.accent
                }
            }
            Line {
                unit: coverCard.unit
                anchors.verticalCenter: parent.verticalCenter
                visible: coverCard.focusedCell !== null && coverCard.focusedCell.rating > 0
                text: coverCard.focusedCell ? (coverCard.focusedCell.rating * 5).toFixed(1) : ""
                color: Tokens.text
                size: 14
                weight: Font.DemiBold
            }
        }
        Walkable {
            id: favBadgeBtn
            objectName: "gamesFavBtn"
            controller: coverCard.controller
            x: parent.width - width - 16 * coverCard.unit
            y: coverStars.y + (coverStars.height - height) / 2
            height: 32 * coverCard.unit
            width: favRow.implicitWidth + 20 * coverCard.unit
            Accessible.name: favWords.text
            KeyNavigation.left: coverCard.listCellsItem
            KeyNavigation.up: coverCard.searchItem
            onActivated: Actions.favourite(coverCard.focusedCell?.key ?? "")
            Rectangle {
                anchors.fill: parent
                radius: height / 2
                color: coverCard.focusedCell && coverCard.focusedCell.favourite ? coverCard.roseBg : "transparent"
                border.width: 1 * coverCard.unit
                border.color: coverCard.focusedCell && coverCard.focusedCell.favourite ? Qt.rgba(246 / 255, 231 / 255, 216 / 255, coverCard.isLight ? 0 : 0.40) : (coverCard.isLight ? ink.pillLine : "transparent")
            }
            Row {
                id: favRow
                anchors.centerIn: parent
                spacing: 7 * coverCard.unit
                Glyph {
                    unit: coverCard.unit
                    anchors.verticalCenter: parent.verticalCenter
                    button: PadGlyph.Search
                    side: 20
                    letterSize: 11
                    padding: 5
                    ink: coverCard.coronaInk
                }
                Line {
                    id: favWords
                    unit: coverCard.unit
                    anchors.verticalCenter: parent.verticalCenter
                    text: coverCard.focusedCell && coverCard.focusedCell.favourite ? Words.desktopUnfavouriteLabel : Words.desktopFavouriteLabel
                    color: coverCard.coronaInk
                    size: 13
                    weight: Font.DemiBold
                }
            }
            FocusRing { anchors.fill: parent; radius: height / 2; pixelScale: coverCard.pixelScale; visible: favBadgeBtn.activeFocus }
        }
    }
}
