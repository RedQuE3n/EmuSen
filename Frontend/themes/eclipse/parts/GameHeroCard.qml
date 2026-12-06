pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Theme

// Upper-right Cover & Facts Card for Eclipse 2.0 Game screen.
Item {
    id: wrap
    required property real unit
    required property real pixelScale
    required property color planetColor
    readonly property string coverSource: Page.cover.length > 0 ? Page.cover : Page.picture
    readonly property real sidePad: 24 * wrap.unit
    readonly property real topPad: 22 * wrap.unit

    height: Math.max((heroArtBox.visible ? 244 : 108) * wrap.unit + 2 * wrap.topPad, heroFacts.height + 2 * wrap.topPad)

    Ink {
        id: ink
    }

    component HeroBadge: Rectangle {
        id: badge
        required property string label
        width: badgeWords.implicitWidth + 20 * wrap.unit
        height: 28 * wrap.unit
        radius: height / 2
        color: ink.glass
        border.width: 1 * wrap.unit
        border.color: ink.plateEdge
        Line {
            id: badgeWords
            unit: wrap.unit
            x: 10 * wrap.unit
            y: (parent.height - height) / 2
            text: badge.label
            color: Tokens.text
            size: 14
            weight: Font.DemiBold
        }
    }

    Rectangle {
        id: heroCard
        objectName: "gameHeroCard"
        anchors.fill: parent
        radius: 22 * wrap.unit
        color: Tokens.inputSurface
        border.width: 1 * wrap.unit
        border.color: ink.plateEdge

        Item {
            id: heroArtBox
            objectName: "gameHeroCover"
            visible: wrap.coverSource.length > 0
            x: wrap.sidePad
            y: wrap.topPad
            width: 196 * wrap.unit
            height: 244 * wrap.unit
            RoundPicture {
                id: heroArt
                objectName: "gameHeroPicture"
                anchors.fill: parent
                source: wrap.coverSource
                radius: 16 * wrap.unit
                crop: true
                pixelScale: wrap.pixelScale
            }
            // Physical media disc/cart emblem stacked on the lower-right of the box art.
            Rectangle {
                id: physicalBadge
                objectName: "gameHeroPhysicalBadge"
                x: parent.width - 42 * wrap.unit
                y: parent.height - 42 * wrap.unit
                width: 52 * wrap.unit
                height: 52 * wrap.unit
                radius: 26 * wrap.unit
                color: Tokens.surfaceRaised
                border.width: 2 * wrap.unit
                border.color: wrap.planetColor
                Rectangle {
                    anchors.centerIn: parent
                    width: 16 * wrap.unit
                    height: 16 * wrap.unit
                    radius: 8 * wrap.unit
                    color: Tokens.surface
                    border.width: 2 * wrap.unit
                    border.color: ink.plateEdge
                }
            }
        }

        Column {
            id: heroFacts
            objectName: "gameHeroFacts"
            x: heroArtBox.visible ? heroArtBox.x + heroArtBox.width + 22 * wrap.unit : wrap.sidePad
            y: (heroCard.height - height) / 2
            width: heroCard.width - x - wrap.sidePad
            spacing: 8 * wrap.unit
            Line {
                objectName: "gameHeroKicker"
                unit: wrap.unit
                width: parent.width
                visible: Page.kicker.length > 0
                text: Page.kicker
                boardLine: true
                capitalization: Font.AllUppercase
                color: ink.rose
                size: 13
                weight: Font.DemiBold
                spacing: 0.16 * 13
                elide: Text.ElideRight
            }
            Line {
                objectName: "gameHeroTitle"
                unit: wrap.unit
                width: parent.width
                visible: Page.title.length > 0
                text: Page.title
                color: Tokens.textStrong
                size: 28
                weight: Tokens.weightTitle
                maximumLineCount: 2
                wrapMode: Text.WordWrap
                lineHeightMode: Text.FixedHeight
                lineHeight: 32
                elide: Text.ElideRight
            }
            Line {
                objectName: "gameHeroMeta"
                unit: wrap.unit
                width: parent.width
                visible: Page.facts.length > 0
                text: Page.facts
                color: Tokens.muted
                size: 18
                weight: Tokens.weightSentence
                maximumLineCount: 4
                wrapMode: Text.WordWrap
                lineHeightMode: Text.FixedHeight
                lineHeight: 25
                elide: Text.ElideRight
            }
            Flow {
                id: heroBadgeRow
                width: parent.width
                spacing: 8 * wrap.unit
                visible: Page.note.length === 0 && (Page.stateCount > 0 || Page.discCount > 1 || Page.patched)
                HeroBadge {
                    objectName: "gameHeroStates"
                    visible: Page.note.length === 0 && Page.stateCount > 0
                    label: Words.line([Words.count(Page.stateCount), Words.desktopStripStates])
                }
                HeroBadge {
                    objectName: "gameHeroDiscs"
                    visible: Page.note.length === 0 && Page.discCount > 1
                    label: Words.line([Words.count(Page.discCount), Words.bigPictureDiscLabel])
                }
                HeroBadge {
                    objectName: "gameHeroPatched"
                    visible: Page.note.length === 0 && Page.patched
                    label: Words.bigPicturePatchedLabel
                }
            }
        }
    }
}
