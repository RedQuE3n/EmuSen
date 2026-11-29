import QtQuick
import QtQuick.Shapes
import EmuSen.Theme

// Themes preview card with rounded screenshot/swatch fallback and Home | Gamelist | Splash live view switcher.
Item {
    id: root
    required property real unit
    property real pixelScale: 1
    property int viewIndex: 0
    readonly property real radius: 22 * root.unit
    readonly property bool hasImage: Settings.previewImage.length > 0 && previewPhoto.status === Image.Ready
    objectName: "asideThemePreview"
    width: 424 * root.unit
    height: 265 * root.unit
    Ink {
        id: ink
    }
    SettingsInk {
        id: own
    }
    // Outer 2 px rim matching rgba(246, 231, 216, 0.5).
    Glow {
        objectName: "asideThemePreviewRim"
        anchors.fill: parent
        radius: root.radius
        color: ink.resumeRim
        spread: 2 * root.unit
        pixelScale: root.pixelScale
    }
    // Stylized four-tile Home swatch card drawn when the theme has no preview PNG.
    Rectangle {
        objectName: "asideThemeSwatch"
        anchors.fill: parent
        radius: root.radius
        color: own.themePreviewGround
        visible: root.viewIndex === 0 && !root.hasImage
        Rectangle {
            objectName: "asideThemeBar0"
            x: 40 * root.unit
            y: 44 * root.unit
            width: 150 * root.unit
            height: 20 * root.unit
            radius: 10 * root.unit
            color: Tokens.text
        }
        Rectangle {
            objectName: "asideThemeBar1"
            x: 40 * root.unit
            y: 84 * root.unit
            width: 90 * root.unit
            height: 12 * root.unit
            radius: 6 * root.unit
            color: own.unsupportedName
        }
        Row {
            objectName: "asideThemeTiles"
            x: 40 * root.unit
            y: 133 * root.unit
            spacing: 14 * root.unit
            Rectangle {
                objectName: "asideThemeTile.0"
                width: 78 * root.unit
                height: 96 * root.unit
                radius: 10 * root.unit
                color: own.swatch0
            }
            Rectangle {
                objectName: "asideThemeTile.1"
                width: 78 * root.unit
                height: 96 * root.unit
                radius: 10 * root.unit
                color: own.swatch1
            }
            Rectangle {
                objectName: "asideThemeTile.2"
                width: 78 * root.unit
                height: 96 * root.unit
                radius: 10 * root.unit
                color: own.swatch2
            }
            Rectangle {
                objectName: "asideThemeTile.3"
                width: 78 * root.unit
                height: 96 * root.unit
                radius: 10 * root.unit
                color: own.swatch3
            }
        }
    }
    // Stylized Gamelist preview layout when the Gamelist tab is selected.
    Rectangle {
        objectName: "asideThemeGamelist"
        anchors.fill: parent
        radius: root.radius
        color: own.themePreviewGround
        visible: root.viewIndex === 1
        Column {
            id: gamelistRows
            x: 24 * root.unit
            y: 52 * root.unit
            width: 170 * root.unit
            spacing: 10 * root.unit
            Repeater {
                model: 5
                Rectangle {
                    required property int index
                    width: gamelistRows.width
                    height: 28 * root.unit
                    radius: 8 * root.unit
                    color: index === 0 ? Tokens.accent : own.row
                    border.width: root.unit
                    border.color: index === 0 ? Tokens.accent : own.rowLine
                }
            }
        }
        Rectangle {
            x: 212 * root.unit
            y: 52 * root.unit
            width: 188 * root.unit
            height: 118 * root.unit
            radius: 12 * root.unit
            color: own.swatch0
            border.width: root.unit
            border.color: own.limbRim
        }
        Rectangle {
            x: 212 * root.unit
            y: 184 * root.unit
            width: 132 * root.unit
            height: 14 * root.unit
            radius: 7 * root.unit
            color: Tokens.text
        }
        Rectangle {
            x: 212 * root.unit
            y: 208 * root.unit
            width: 172 * root.unit
            height: 10 * root.unit
            radius: 5 * root.unit
            color: own.unsupportedName
        }
    }
    // Stylized Splash preview layout when the Splash tab is selected.
    Rectangle {
        objectName: "asideThemeSplash"
        anchors.fill: parent
        radius: root.radius
        color: own.limb
        visible: root.viewIndex === 2
        Rectangle {
            anchors.centerIn: parent
            anchors.verticalCenterOffset: -12 * root.unit
            width: 112 * root.unit
            height: 112 * root.unit
            radius: 56 * root.unit
            color: own.limb
            border.width: 3 * root.unit
            border.color: own.limbRim
        }
        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter
            y: 196 * root.unit
            width: 120 * root.unit
            height: 14 * root.unit
            radius: 7 * root.unit
            color: Tokens.text
        }
        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter
            y: 220 * root.unit
            width: 170 * root.unit
            height: 9 * root.unit
            radius: 4.5 * root.unit
            color: own.ringEnd
        }
    }
    // Theme screenshot masked to the card's 22 px rounded rectangle when a preview URL is provided.
    Image {
        id: previewPhoto
        visible: false
        source: Settings.previewImage
        fillMode: Image.PreserveAspectCrop
        asynchronous: false
        width: Math.ceil(root.width * root.pixelScale)
        height: Math.ceil(root.height * root.pixelScale)
        sourceSize.width: width
        sourceSize.height: height
    }
    ShaderEffectSource {
        id: previewSource
        sourceItem: root.hasImage ? previewPhoto : null
        hideSource: false
        visible: false
        textureSize: Qt.size(Math.max(1, previewPhoto.width), Math.max(1, previewPhoto.height))
    }
    Shape {
        objectName: "asideThemeImage"
        anchors.fill: parent
        visible: root.viewIndex === 0 && root.hasImage
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeColor: "transparent"
            fillColor: "transparent"
            fillItem: previewSource
            fillTransform: PlanarTransform.fromScale(root.width / Math.max(1, previewSource.textureSize.width), root.height / Math.max(1, previewSource.textureSize.height))
            PathRectangle {
                width: root.width
                height: root.height
                radius: root.radius
            }
        }
    }
    // Compact three-mode live preview switcher dots (0=Home, 1=Gamelist, 2=Splash) with zero literal text.
    Row {
        objectName: "asideThemePreviewModes"
        anchors.right: parent.right
        anchors.rightMargin: 12 * root.unit
        y: 12 * root.unit
        spacing: 6 * root.unit
        z: 5
        Repeater {
            model: 3
            Rectangle {
                id: modePill
                required property int index
                readonly property bool active: root.viewIndex === modePill.index
                objectName: "asideThemeMode." + modePill.index
                width: (modePill.active ? 28 : 14) * root.unit
                height: 12 * root.unit
                radius: 6 * root.unit
                color: modePill.active ? Tokens.accent : own.row
                border.width: root.unit
                border.color: modePill.active ? Tokens.accent : own.rowLine
                TapHandler {
                    onTapped: root.viewIndex = modePill.index
                }
            }
        }
    }
}
