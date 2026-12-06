pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Shapes
import EmuSen.Theme

// Right monolith for Eclipse 2.0 Games: 16:9 preview stage, media source chips, six telemetry facts, synopsis, and fact tags.
Rectangle {
    id: rightMonolith
    objectName: "gamesAside"
    required property real unit
    required property real pixelScale
    required property bool isLight
    required property var focusedCell
    required property bool factsHere
    required property string focusedYear
    required property string focusedArt
    required property int mediaAt
    required property bool previewMuted
    required property string gameEngine
    required property bool gameLibretro
    required property color systemGlow
    required property color gameSystemGlow
    required property color successInk
    required property color roseBg
    required property color glassTop
    required property color glassFoot
    required property color glassEdge
    required property color tileFill
    required property color tileEdge
    readonly property real pad: 22 * rightMonolith.unit
    readonly property real innerW: rightMonolith.width - 2 * rightMonolith.pad
    readonly property alias previewStageItem: previewVideoWrap
    signal toggleMuteRequested()

    Ink {
        id: ink
    }
    GamesInk {
        id: own
    }

    radius: 26 * rightMonolith.unit
    gradient: Gradient {
        GradientStop { position: 0.0; color: rightMonolith.glassTop }
        GradientStop { position: 1.0; color: rightMonolith.glassFoot }
    }
    border.width: 1 * rightMonolith.unit
    border.color: rightMonolith.glassEdge

    Row {
        x: rightMonolith.pad
        y: 18 * rightMonolith.unit
        height: 34 * rightMonolith.unit
        spacing: 10 * rightMonolith.unit
        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            width: 8 * rightMonolith.unit
            height: width
            radius: width / 2
            color: rightMonolith.mediaAt === 0 ? rightMonolith.successInk : Tokens.muted
        }
        Line {
            objectName: "gamesMediaWords"
            unit: rightMonolith.unit
            anchors.verticalCenter: parent.verticalCenter
            text: rightMonolith.mediaAt === 0 ? (rightMonolith.previewMuted ? Words.desktopIdleStatus : Words.desktopRunningStatus) : Words.desktopStripShot
            color: Tokens.textStrong
            size: 15
            weight: Font.DemiBold
        }
    }

    // Video, fanart, cover: the source the stage shows, lit.
    Rectangle {
        id: mediaSource
        objectName: "gamesMediaSource"
        x: rightMonolith.width - rightMonolith.pad - width
        y: 18 * rightMonolith.unit
        width: mediaRow.implicitWidth + 8 * rightMonolith.unit
        height: 34 * rightMonolith.unit
        radius: height / 2
        color: ink.glass
        border.width: 1 * rightMonolith.unit
        border.color: ink.plateEdge
        Row {
            id: mediaRow
            anchors.centerIn: parent
            spacing: 4 * rightMonolith.unit
            Repeater {
                model: 3
                Rectangle {
                    id: mediaChip
                    required property int index
                    readonly property bool lit: rightMonolith.mediaAt === mediaChip.index
                    readonly property color mark: mediaChip.lit ? Tokens.overAccent : Tokens.muted
                    objectName: "gamesMediaChip." + mediaChip.index
                    width: 40 * rightMonolith.unit
                    height: 26 * rightMonolith.unit
                    radius: height / 2
                    color: mediaChip.lit ? Tokens.accent : "transparent"
                    Shape {
                        visible: mediaChip.index === 0
                        anchors.centerIn: parent
                        width: 10 * rightMonolith.unit
                        height: 12 * rightMonolith.unit
                        preferredRendererType: Shape.CurveRenderer
                        ShapePath {
                            fillColor: mediaChip.mark
                            strokeColor: "transparent"
                            startX: 0
                            startY: 0
                            PathLine { x: 10 * rightMonolith.unit; y: 6 * rightMonolith.unit }
                            PathLine { x: 0; y: 12 * rightMonolith.unit }
                            PathLine { x: 0; y: 0 }
                        }
                    }
                    Rectangle {
                        visible: mediaChip.index === 1
                        anchors.centerIn: parent
                        width: 18 * rightMonolith.unit
                        height: 11 * rightMonolith.unit
                        radius: 2 * rightMonolith.unit
                        color: "transparent"
                        border.width: 1.6 * rightMonolith.unit
                        border.color: mediaChip.mark
                    }
                    Rectangle {
                        visible: mediaChip.index === 2
                        anchors.centerIn: parent
                        width: 10 * rightMonolith.unit
                        height: 14 * rightMonolith.unit
                        radius: 2 * rightMonolith.unit
                        color: "transparent"
                        border.width: 1.6 * rightMonolith.unit
                        border.color: mediaChip.mark
                    }
                }
            }
        }
    }

    Glow {
        objectName: "gamesPreviewGlow"
        x: previewVideoWrap.x
        y: previewVideoWrap.y
        width: previewVideoWrap.width
        height: previewVideoWrap.height
        radius: previewVideoWrap.radius
        color: Qt.rgba(rightMonolith.systemGlow.r, rightMonolith.systemGlow.g, rightMonolith.systemGlow.b, rightMonolith.isLight ? 0.18 : 0.24)
        blur: 40 * rightMonolith.unit
        spread: 0
        pixelScale: rightMonolith.pixelScale
    }

    Rectangle {
        id: previewVideoWrap
        objectName: "gamesPreviewStage"
        x: rightMonolith.pad
        y: 64 * rightMonolith.unit
        width: rightMonolith.innerW
        height: Math.round(rightMonolith.innerW * 9 / 16)
        radius: 18 * rightMonolith.unit
        color: ink.ground
        border.width: 1 * rightMonolith.unit
        border.color: ink.plateEdge
        clip: true
        RoundPicture {
            objectName: "gamesPreviewArt"
            readonly property bool backdrop: true
            anchors.fill: parent
            radius: 18 * rightMonolith.unit
            crop: true
            opacity: rightMonolith.mediaAt === 2 ? 0.32 : 1
            pixelScale: rightMonolith.pixelScale
            source: rightMonolith.focusedArt
        }
        Rectangle {
            visible: rightMonolith.mediaAt === 2
            anchors.fill: parent
            radius: 18 * rightMonolith.unit
            color: Qt.rgba(ink.ground.r, ink.ground.g, ink.ground.b, 0.55)
        }
        RoundPicture {
            objectName: "gamesPreviewCover"
            visible: rightMonolith.mediaAt === 2
            anchors.fill: parent
            anchors.margins: 18 * rightMonolith.unit
            radius: 0
            crop: false
            pixelScale: rightMonolith.pixelScale
            source: visible && rightMonolith.focusedCell ? rightMonolith.focusedCell.cover : ""
        }
        Rectangle {
            objectName: "gamesPreviewMute"
            visible: rightMonolith.mediaAt === 0
            x: parent.width - width - 12 * rightMonolith.unit
            y: 12 * rightMonolith.unit
            width: muteWords.implicitWidth + 20 * rightMonolith.unit
            height: 26 * rightMonolith.unit
            radius: height / 2
            color: ink.glass
            TapHandler { onTapped: rightMonolith.toggleMuteRequested() }
            Line {
                id: muteWords
                unit: rightMonolith.unit
                anchors.centerIn: parent
                text: rightMonolith.previewMuted ? Words.desktopIdleStatus : Words.desktopRunningStatus
                color: Tokens.text
                size: 11
            }
        }
    }

    Rectangle {
        x: previewVideoWrap.x - 1.5 * rightMonolith.unit
        y: previewVideoWrap.y - 1.5 * rightMonolith.unit
        width: previewVideoWrap.width + 3 * rightMonolith.unit
        height: previewVideoWrap.height + 3 * rightMonolith.unit
        radius: previewVideoWrap.radius + 1.5 * rightMonolith.unit
        color: "transparent"
        border.width: 1.5 * rightMonolith.unit
        border.color: rightMonolith.isLight ? ink.plateEdge : Qt.rgba(246 / 255, 231 / 255, 216 / 255, 0.30)
    }

    Grid {
        id: previewSpecs
        objectName: "gamesFacts"
        readonly property real cellW: (rightMonolith.innerW - 2 * previewSpecs.columnSpacing) / 3
        x: rightMonolith.pad
        y: previewVideoWrap.y + previewVideoWrap.height + 14 * rightMonolith.unit
        width: rightMonolith.innerW
        columns: 3
        rowSpacing: 10 * rightMonolith.unit
        columnSpacing: 10 * rightMonolith.unit
        component SpecCell: Rectangle {
            id: sc
            required property int factIndex
            required property string lbl
            required property string val
            property bool lead: false
            property bool starred: false
            property string coreName: ""
            property bool coreLibretro: false
            objectName: "gamesFact." + sc.factIndex
            width: previewSpecs.cellW
            height: 80 * rightMonolith.unit
            radius: 14 * rightMonolith.unit
            color: sc.lead ? Qt.rgba(rightMonolith.gameSystemGlow.r, rightMonolith.gameSystemGlow.g, rightMonolith.gameSystemGlow.b, 0.10) : rightMonolith.tileFill
            border.width: 1 * rightMonolith.unit
            border.color: sc.lead ? Qt.rgba(rightMonolith.gameSystemGlow.r, rightMonolith.gameSystemGlow.g, rightMonolith.gameSystemGlow.b, 0.40) : rightMonolith.tileEdge
            GamesStar { visible: sc.starred; unit: rightMonolith.unit; side: 14; x: 16 * rightMonolith.unit; y: 16 * rightMonolith.unit; ink: Tokens.muted }
            Line { objectName: "gamesFactLabel." + sc.factIndex; unit: rightMonolith.unit; x: 16 * rightMonolith.unit; y: 14 * rightMonolith.unit; width: parent.width - 32 * rightMonolith.unit; elide: Text.ElideRight; text: sc.lbl; color: Tokens.muted; size: 13; weight: Font.Medium }
            Row {
                x: 16 * rightMonolith.unit
                y: 40 * rightMonolith.unit
                width: parent.width - 32 * rightMonolith.unit
                spacing: 6 * rightMonolith.unit
                Line {
                    objectName: "gamesFactValue." + sc.factIndex
                    unit: rightMonolith.unit
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.min(implicitWidth, parent.width - (valSym.visible ? valSym.width + parent.spacing : 0))
                    elide: Text.ElideRight
                    text: sc.val.length > 0 ? sc.val : Words.desktopDash
                    color: Tokens.textStrong
                    size: 20
                    weight: Font.DemiBold
                }
                CoreSymbol {
                    id: valSym
                    objectName: "gamesFactSymbol." + sc.factIndex
                    anchors.verticalCenter: parent.verticalCenter
                    name: sc.coreName
                    libretro: sc.coreLibretro
                    unit: rightMonolith.unit
                    side: 18
                    fallbackInk: Tokens.textStrong
                    cut: Tokens.surfaceRaised
                }
            }
        }
        SpecCell { factIndex: 0; lead: true; lbl: Words.desktopFactCore; val: rightMonolith.gameEngine.length > 0 ? rightMonolith.gameEngine : (rightMonolith.focusedCell ? rightMonolith.focusedCell.consoleName : ""); coreName: rightMonolith.gameEngine; coreLibretro: rightMonolith.gameLibretro }
        SpecCell { factIndex: 1; lbl: Words.desktopTableColumns[3]; val: rightMonolith.focusedYear }
        SpecCell { factIndex: 4; lbl: Words.desktopFactPlayers; val: rightMonolith.factsHere ? Browse.players : "" }
        SpecCell { factIndex: 3; readonly property bool timed: rightMonolith.factsHere && Browse.timePlayed.length > 0; lbl: !timed && rightMonolith.focusedCell && rightMonolith.focusedCell.lastPlayedWords.length > 0 ? Words.desktopFactLastPlayed : Words.desktopFactPlayed; val: timed ? Browse.timePlayed : (rightMonolith.focusedCell ? rightMonolith.focusedCell.lastPlayedWords : "") }
        SpecCell { factIndex: 2; lbl: Words.desktopStripStates; val: rightMonolith.factsHere && Browse.states > 0 ? Words.count(Browse.states) : (rightMonolith.focusedCell && rightMonolith.focusedCell.statesCount > 0 ? Words.count(rightMonolith.focusedCell.statesCount) : Words.count(0)) }
        SpecCell { factIndex: 5; starred: true; lbl: ""; val: rightMonolith.focusedCell && rightMonolith.focusedCell.rating > 0 ? (rightMonolith.focusedCell.rating * 5).toFixed(1) : "" }
    }

    Column {
        id: aboutCol
        x: rightMonolith.pad
        y: previewSpecs.y + previewSpecs.height + 16 * rightMonolith.unit
        width: rightMonolith.innerW
        spacing: 12 * rightMonolith.unit
        Line {
            id: about
            objectName: "description"
            visible: rightMonolith.factsHere && Browse.description.length > 0
            unit: rightMonolith.unit
            width: parent.width
            text: rightMonolith.factsHere ? Browse.description : ""
            wrapMode: Text.WordWrap
            maximumLineCount: Math.max(3, Math.floor((rightMonolith.height - rightMonolith.pad - aboutCol.y - (chips.implicitHeight > 0 ? chips.implicitHeight + aboutCol.spacing : 0)) / (25 * rightMonolith.unit)))
            elide: Text.ElideRight
            color: own.words
            size: 16
            lineHeightMode: Text.FixedHeight
            lineHeight: 25
        }
        Flow {
            id: chips
            objectName: "gamesChips"
            width: parent.width
            spacing: 8 * rightMonolith.unit
            component FactTag: Rectangle {
                id: ftag
                required property string tagText
                property color bg: Qt.rgba(Tokens.text.r, Tokens.text.g, Tokens.text.b, 0.04)
                property color fg: Tokens.text
                visible: ftag.tagText.length > 0
                height: 30 * rightMonolith.unit
                width: visible ? ftagTxt.implicitWidth + 24 * rightMonolith.unit : 0
                radius: height / 2
                color: ftag.bg
                border.width: 1 * rightMonolith.unit
                border.color: ink.plateEdge
                Line { id: ftagTxt; unit: rightMonolith.unit; anchors.centerIn: parent; text: ftag.tagText; color: ftag.fg; size: 13; weight: Font.Medium }
            }
            FactTag { objectName: "genreChip"; tagText: rightMonolith.factsHere ? Browse.genre : "" }
            FactTag { objectName: "playersChip"; tagText: rightMonolith.factsHere ? Browse.players : "" }
            FactTag { tagText: rightMonolith.focusedCell && rightMonolith.focusedCell.patched ? Words.bigPicturePatchedLabel : ""; bg: rightMonolith.roseBg; fg: ink.rose }
            FactTag { tagText: rightMonolith.focusedCell && rightMonolith.focusedCell.discCount > 1 ? Words.line([Words.count(rightMonolith.focusedCell.discCount), Words.bigPictureDiscLabel]) : "" }
        }
    }
}
