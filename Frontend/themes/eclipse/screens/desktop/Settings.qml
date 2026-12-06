pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Shapes
import EmuSen.Theme
import "../../parts"
import "../../parts/desktop"

// Eclipse Schema 2 Desktop Settings & Tools screen: unified 6 Settings + 6 Tools rail, interactive rows, inline Themes, and live detail pane.
ThemeScreen {
    id: screen
    objectName: "eclipseDesktopSettingsScreen"
    role: ThemeScreen.DesktopSettings

    Item {
        id: root
        objectName: "eclipseDesktopSettings"
        anchors.fill: parent
        readonly property real px: Math.max(0.84, root.height / 1000)
        readonly property bool showingThemes: Settings.toolIndex === 5
        readonly property string filterNeedle: Settings.filter.trim().toLowerCase()
        readonly property string toolsSectionKey: Words.desktopToolsHeading.toLowerCase()

        DesktopInk {
            id: ink
        }

        DesktopBackdrop {
            anchors.fill: parent
            px: root.px
            pixelScale: root.px
            showLimb: true
        }

        ColumnLayout {
            anchors.fill: parent
            spacing: 0

            DesktopTopRibbon {
                px: root.px
                showInspectorToggle: true
                showViewSwitcher: false
            }

            RowLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                spacing: 0

                // Left Settings & Tools navigation rail.
                DesktopSettingsRail {
                    px: root.px
                    showingThemes: root.showingThemes
                    toolsSectionKey: root.toolsSectionKey
                }

                // Center stage: Settings rows or inline Themes Manager.
                Item {
                    Layout.fillWidth: true
                    Layout.fillHeight: true

                    // Settings rows pane.
                    ColumnLayout {
                        visible: !root.showingThemes
                        anchors.fill: parent
                        anchors.margins: Math.round(22 * root.px)
                        spacing: Math.round(14 * root.px)

                        RowLayout {
                            Layout.fillWidth: true
                            spacing: Math.round(10 * root.px)

                            Rectangle {
                                visible: Settings.canBack
                                activeFocusOnTab: true
                                Accessible.role: Accessible.Button
                                Accessible.name: Words.desktopBackLabel
                                Layout.preferredHeight: Math.round(28 * root.px)
                                radius: height / 2
                                color: ink.surfaceRaised
                                border.width: activeFocus ? 2 : 1
                                border.color: activeFocus ? ink.corona : ink.pillBorder
                                implicitWidth: backTxt.implicitWidth + Math.round(18 * root.px)

                                Text {
                                    id: backTxt
                                    anchors.centerIn: parent
                                    text: Words.desktopBackLabel
                                    color: ink.textStrong
                                    font.family: Tokens.faceInterface
                                    font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                    font.weight: Tokens.weightTitle
                                }

                                Keys.onPressed: (event) => {
                                    if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) {
                                        event.accepted = true
                                        Actions.settingsBack()
                                    }
                                }

                                TapHandler {
                                    onTapped: Actions.settingsBack()
                                }
                            }

                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 2

                                Text {
                                    visible: Settings.trailLine.length > 0
                                    text: Settings.trailLine
                                    color: ink.rose
                                    font.family: Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                }

                                Text {
                                    objectName: "eclipseDesktopSettingsHeading"
                                    text: Settings.heading
                                    color: ink.textStrong
                                    font.family: Tokens.faceInterface
                                    font.pixelSize: Math.max(20, Math.round(Tokens.fontTitle * root.px))
                                    font.weight: Tokens.weightTitle
                                }
                            }

                            Rectangle {
                                activeFocusOnTab: true
                                Accessible.role: Accessible.Button
                                Accessible.name: Words.desktopModifiedOnlyLabel
                                Layout.preferredHeight: Math.round(28 * root.px)
                                radius: height / 2
                                color: Settings.modifiedOnly ? ink.accent : ink.glass
                                border.width: activeFocus ? 2 : 1
                                border.color: activeFocus ? ink.corona : (Settings.modifiedOnly ? ink.accent : ink.hairline)
                                implicitWidth: modTxt.implicitWidth + Math.round(20 * root.px)

                                Text {
                                    id: modTxt
                                    anchors.centerIn: parent
                                    text: Words.desktopModifiedOnlyLabel
                                    color: Settings.modifiedOnly ? ink.overAccent : ink.text
                                    font.family: Tokens.faceInterface
                                    font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                    font.weight: Tokens.weightTitle
                                }

                                Keys.onPressed: (event) => {
                                    if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) {
                                        event.accepted = true
                                        Actions.settingsSetModifiedOnly(!Settings.modifiedOnly)
                                    }
                                }

                                TapHandler {
                                    onTapped: Actions.settingsSetModifiedOnly(!Settings.modifiedOnly)
                                }
                            }
                        }

                        EdgeFade {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            fadeTop: !settingsList.atYBeginning
                            fadeBottom: !settingsList.atYEnd
                            length: Math.round(14 * root.px)

                            ListView {
                                id: settingsList
                                objectName: "eclipseDesktopSettingsRows"
                                anchors.fill: parent
                                clip: true
                                spacing: 0
                                model: Settings.rows
                                readonly property real usableWidth: Math.max(1, width - Math.max(12, Math.ceil(settingsScrollBar.width) + 2))
                                readonly property bool fadeTop: !atYBeginning
                                readonly property bool fadeBottom: !atYEnd
                                ScrollBar.vertical: ScrollBar {
                                    id: settingsScrollBar
                                    policy: ScrollBar.AsNeeded
                                }

                                delegate: Item {
                                    id: sRow
                                    required property int index
                                    required property string key
                                    required property string label
                                    required property string about
                                    required property string value
                                    required property bool isSwitch
                                    required property bool switchOn
                                    required property bool isChoice
                                    required property bool isSlider
                                    required property bool isDoor
                                    required property bool isModified
                                    required property bool marked
                                    required property bool code
                                    readonly property bool matchesFilter: root.filterNeedle.length === 0 || (sRow.label + sRow.about + sRow.value).toLowerCase().indexOf(root.filterNeedle) >= 0
                                    readonly property bool shown: (!Settings.modifiedOnly || sRow.isModified) && sRow.matchesFilter
                                    readonly property bool focused: Settings.focused === sRow.index
                                    activeFocusOnTab: sRow.shown
                                    Accessible.role: Accessible.Button
                                    Accessible.name: sRow.label
                                    width: settingsList.usableWidth
                                    visible: sRow.shown
                                    height: sRow.shown ? Math.round(66 * root.px) : 0

                                    Keys.onPressed: (event) => {
                                        if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) {
                                            Actions.settingsFocus(sRow.index)
                                            if (sRow.isSwitch || sRow.isDoor) Actions.settingsChoose(sRow.index)
                                            event.accepted = true
                                        }
                                    }

                                    Rectangle {
                                        anchors.left: parent.left
                                        anchors.right: parent.right
                                        anchors.top: parent.top
                                        height: Math.round(58 * root.px)
                                        radius: Math.round(10 * root.px)
                                        color: sRow.focused ? ink.glowWeak : sRowHover.hovered ? ink.cardHover : ink.surfaceRaised
                                        border.width: sRow.focused || sRow.activeFocus ? 1.5 : 1
                                        border.color: sRow.focused || sRow.activeFocus ? ink.corona : ink.hairline

                                        RowLayout {
                                            anchors.fill: parent
                                            anchors.leftMargin: Math.round(14 * root.px)
                                            anchors.rightMargin: Math.round(14 * root.px)
                                            spacing: Math.round(12 * root.px)

                                            ColumnLayout {
                                                Layout.fillWidth: true
                                                spacing: 2

                                                RowLayout {
                                                    spacing: Math.round(6 * root.px)

                                                    Text {
                                                        text: sRow.label
                                                        color: ink.textStrong
                                                        font.family: Tokens.faceInterface
                                                        font.pixelSize: Math.max(12, Math.round(Tokens.fontRow * root.px))
                                                        font.weight: Tokens.weightTitle
                                                    }

                                                    Rectangle {
                                                        visible: sRow.isModified || sRow.marked
                                                        Layout.preferredWidth: Math.round(6 * root.px)
                                                        Layout.preferredHeight: Layout.preferredWidth
                                                        radius: width / 2
                                                        color: ink.accent
                                                    }
                                                }

                                                Text {
                                                    visible: sRow.about.length > 0
                                                    Layout.fillWidth: true
                                                    elide: Text.ElideRight
                                                    text: sRow.about
                                                    color: ink.dim
                                                    font.family: Tokens.faceInterface
                                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                                }
                                            }

                                            // Boolean switch control.
                                            Rectangle {
                                                visible: sRow.isSwitch
                                                Layout.preferredWidth: Math.round(44 * root.px)
                                                Layout.preferredHeight: Math.round(24 * root.px)
                                                radius: height / 2
                                                color: sRow.switchOn ? ink.accent : ink.track

                                                Rectangle {
                                                    x: sRow.switchOn ? parent.width - width - 3 : 3
                                                    anchors.verticalCenter: parent.verticalCenter
                                                    width: Math.round(18 * root.px)
                                                    height: width
                                                    radius: width / 2
                                                    color: ink.overAccent
                                                }
                                            }

                                            // Value pill + steppers.
                                            RowLayout {
                                                visible: !sRow.isSwitch && sRow.value.length > 0
                                                spacing: Math.round(6 * root.px)

                                                Rectangle {
                                                    visible: sRow.isChoice || sRow.isSlider
                                                    activeFocusOnTab: sRow.shown && (sRow.isChoice || sRow.isSlider)
                                                    Accessible.role: Accessible.Button
                                                    Accessible.name: sRow.label
                                                    Layout.preferredWidth: Math.round(24 * root.px)
                                                    Layout.preferredHeight: Layout.preferredWidth
                                                    radius: width / 2
                                                    color: ink.glass
                                                    border.width: activeFocus ? 2 : 1
                                                    border.color: activeFocus ? ink.corona : ink.hairline

                                                    DesktopGlyph {
                                                        anchors.centerIn: parent
                                                        width: Math.round(11 * root.px)
                                                        height: width
                                                        kind: 3
                                                        color: ink.textStrong
                                                    }

                                                    Keys.onPressed: (event) => {
                                                        if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) {
                                                            event.accepted = true
                                                            Actions.settingsFocus(sRow.index)
                                                            Actions.settingsStep(sRow.index, -1)
                                                        }
                                                    }

                                                    TapHandler {
                                                        onTapped: {
                                                            Actions.settingsFocus(sRow.index)
                                                            Actions.settingsStep(sRow.index, -1)
                                                        }
                                                    }
                                                }

                                                Rectangle {
                                                    activeFocusOnTab: sRow.shown && !sRow.isSwitch && sRow.value.length > 0
                                                    Accessible.role: Accessible.Button
                                                    Accessible.name: sRow.value
                                                    Layout.preferredHeight: Math.round(28 * root.px)
                                                    radius: height / 2
                                                    color: ink.glass
                                                    border.width: activeFocus ? 2 : 1
                                                    border.color: activeFocus ? ink.corona : ink.pillBorder
                                                    implicitWidth: valTxt.implicitWidth + Math.round(20 * root.px)

                                                    Text {
                                                        id: valTxt
                                                        anchors.centerIn: parent
                                                        text: sRow.value
                                                        color: ink.textStrong
                                                        font.family: sRow.code ? Tokens.faceCode : Tokens.faceInterface
                                                        font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                                        font.weight: Tokens.weightTitle
                                                    }

                                                    Keys.onPressed: (event) => {
                                                        if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) {
                                                            event.accepted = true
                                                            Actions.settingsFocus(sRow.index)
                                                            Actions.settingsChoose(sRow.index)
                                                        }
                                                    }

                                                    TapHandler {
                                                        onTapped: {
                                                            Actions.settingsFocus(sRow.index)
                                                            Actions.settingsChoose(sRow.index)
                                                        }
                                                    }
                                                }

                                                Rectangle {
                                                    visible: sRow.isChoice || sRow.isSlider
                                                    activeFocusOnTab: sRow.shown && (sRow.isChoice || sRow.isSlider)
                                                    Accessible.role: Accessible.Button
                                                    Accessible.name: sRow.label
                                                    Layout.preferredWidth: Math.round(24 * root.px)
                                                    Layout.preferredHeight: Layout.preferredWidth
                                                    radius: width / 2
                                                    color: ink.glass
                                                    border.width: activeFocus ? 2 : 1
                                                    border.color: activeFocus ? ink.corona : ink.hairline

                                                    DesktopGlyph {
                                                        anchors.centerIn: parent
                                                        width: Math.round(11 * root.px)
                                                        height: width
                                                        kind: 4
                                                        color: ink.textStrong
                                                    }

                                                    Keys.onPressed: (event) => {
                                                        if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) {
                                                            event.accepted = true
                                                            Actions.settingsFocus(sRow.index)
                                                            Actions.settingsStep(sRow.index, 1)
                                                        }
                                                    }

                                                    TapHandler {
                                                        onTapped: {
                                                            Actions.settingsFocus(sRow.index)
                                                            Actions.settingsStep(sRow.index, 1)
                                                        }
                                                    }
                                                }
                                            }

                                            DesktopGlyph {
                                                visible: sRow.isDoor && sRow.value.length === 0
                                                Layout.preferredWidth: Math.round(13 * root.px)
                                                Layout.preferredHeight: Layout.preferredWidth
                                                kind: 4
                                                color: ink.muted
                                            }
                                        }

                                        HoverHandler {
                                            id: sRowHover
                                        }

                                        TapHandler {
                                            onTapped: {
                                                Actions.settingsFocus(sRow.index)
                                                if (sRow.isSwitch || sRow.isDoor) Actions.settingsChoose(sRow.index)
                                            }
                                        }
                                        }
                                }
                            }
                        }
                    }

                    // Inline Themes Manager pane when Settings.toolIndex === 5.
                    DesktopSettingsThemesPane {
                        px: root.px
                        showingThemes: root.showingThemes
                    }
                }

                // Right live detail & preview pane.
                Rectangle {
                    objectName: "eclipseDesktopSettingsAside"
                    visible: Workspace.inspectorOpen
                    Layout.fillHeight: true
                    Layout.preferredWidth: Math.round(332 * root.px)
                    color: ink.railSurface
                    border.width: 1
                    border.color: ink.hairline

                    EdgeFade {
                        anchors.fill: parent
                        anchors.margins: Math.round(18 * root.px)
                        fadeTop: !asideFlick.atYBeginning
                        fadeBottom: !asideFlick.atYEnd
                        length: Math.round(12 * root.px)

                        Flickable {
                            id: asideFlick
                            anchors.fill: parent
                            contentWidth: width
                            contentHeight: asideCol.implicitHeight
                            clip: true
                            boundsBehavior: Flickable.StopAtBounds
                            readonly property bool fadeTop: !atYBeginning
                            readonly property bool fadeBottom: !atYEnd

                            ColumnLayout {
                                id: asideCol
                                width: asideFlick.width
                                spacing: Math.round(12 * root.px)

                                Text {
                                    text: Words.desktopAboutDetailHeading
                                    color: ink.muted
                                    font.family: Tokens.faceInterface
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                    font.weight: Tokens.weightWordmark
                                    font.letterSpacing: 1.1
                                }

                                // Live visual preview plate (theme screenshot, settings screenshot, or Eclipse shader/planet plate).
                                Rectangle {
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: Math.round(156 * root.px)
                                    radius: Math.round(10 * root.px)
                                    color: ink.surfaceRaised
                                    border.width: 1
                                    border.color: ink.hairline

                                    DesktopArtTile {
                                        anchors.fill: parent
                                        anchors.margins: 1
                                        visible: root.showingThemes ? Themes.preview.length === 0 : Settings.shot.length === 0
                                        px: root.px
                                        radius: 9
                                        planet: Settings.cardPlanet >= 0 ? Settings.cardPlanet : Settings.section
                                        slot: Settings.section + 2
                                        pixelScale: root.px
                                    }

                                    RoundPicture {
                                        anchors.fill: parent
                                        anchors.margins: 1
                                        visible: root.showingThemes ? Themes.preview.length > 0 : Settings.shot.length > 0
                                        source: root.showingThemes ? Themes.preview : Settings.shot
                                        radius: Math.round(9 * root.px)
                                        crop: true
                                        pixelScale: root.px
                                    }

                                    Rectangle {
                                        visible: !root.showingThemes && Settings.caption.length > 0
                                        anchors.left: parent.left
                                        anchors.top: parent.top
                                        anchors.margins: Math.round(10 * root.px)
                                        height: Math.round(24 * root.px)
                                        radius: height / 2
                                        color: ink.overArtScrim
                                        border.width: 1
                                        border.color: ink.pillBorder
                                        implicitWidth: capTxt.implicitWidth + Math.round(16 * root.px)

                                        Text {
                                            id: capTxt
                                            anchors.centerIn: parent
                                            text: Settings.caption
                                            color: ink.overArt
                                            font.family: Tokens.faceInterface
                                            font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                            font.weight: Tokens.weightTitle
                                        }
                                    }
                                }

                                Text {
                                    Layout.fillWidth: true
                                    wrapMode: Text.WordWrap
                                    text: root.showingThemes ? Themes.name : (Settings.aboutHeading.length > 0 ? Settings.aboutHeading : Settings.heading)
                                    color: ink.textStrong
                                    font.family: Tokens.faceInterface
                                    font.pixelSize: Math.max(16, Math.round(20 * root.px))
                                    font.weight: Tokens.weightTitle
                                }

                                Text {
                                    Layout.fillWidth: true
                                    wrapMode: Text.WordWrap
                                    text: root.showingThemes ? Themes.line : Settings.sentence
                                    color: ink.text
                                    font.family: Tokens.faceInterface
                                    font.pixelSize: Math.max(11, Math.round(13 * root.px))
                                }

                                ColumnLayout {
                                    visible: !root.showingThemes
                                    Layout.fillWidth: true
                                    spacing: Math.round(6 * root.px)

                                    Repeater {
                                        model: Settings.lines
                                        delegate: Text {
                                            id: aLine
                                            required property string modelData
                                            Layout.fillWidth: true
                                            wrapMode: Text.WordWrap
                                            text: aLine.modelData
                                            color: ink.text
                                            font.family: Tokens.faceInterface
                                            font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                        }
                                    }

                                    Repeater {
                                        model: Settings.muted
                                        delegate: Text {
                                            id: mLine
                                            required property string modelData
                                            Layout.fillWidth: true
                                            wrapMode: Text.WordWrap
                                            text: mLine.modelData
                                            color: ink.muted
                                            font.family: Tokens.faceInterface
                                            font.pixelSize: Math.max(11, Math.round(12 * root.px))
                                        }
                                    }
                                }

                                Text {
                                    visible: root.showingThemes && Themes.findings.length > 0
                                    Layout.fillWidth: true
                                    wrapMode: Text.WordWrap
                                    text: Themes.findings
                                    color: ink.dim
                                    font.family: Tokens.faceCode
                                    font.pixelSize: Math.max(10, Math.round(11 * root.px))
                                }
                            }
                        }
                    }
                }
            }

            DesktopStatusBar {
                px: root.px
            }
        }
    }
}
