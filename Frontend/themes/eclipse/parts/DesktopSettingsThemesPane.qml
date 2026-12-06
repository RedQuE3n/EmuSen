pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import EmuSen.Theme
import "desktop"

// Inline Themes Manager pane for Eclipse Desktop Settings when Settings.toolIndex === 5.
ColumnLayout {
    id: pane
    required property real px
    required property bool showingThemes

    visible: pane.showingThemes
    anchors.fill: parent
    anchors.margins: Math.round(22 * pane.px)
    spacing: Math.round(14 * pane.px)

    DesktopInk {
        id: ink
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: Math.round(12 * pane.px)

        Rectangle {
            activeFocusOnTab: pane.showingThemes
            Accessible.role: Accessible.Button
            Accessible.name: Words.desktopBackLabel
            Layout.preferredHeight: Math.round(28 * pane.px)
            radius: height / 2
            color: ink.surfaceRaised
            border.width: activeFocus ? 2 : 1
            border.color: activeFocus ? ink.corona : ink.pillBorder
            implicitWidth: tBackTxt.implicitWidth + Math.round(18 * pane.px)

            Text {
                id: tBackTxt
                anchors.centerIn: parent
                text: Words.desktopBackLabel
                color: ink.textStrong
                font.family: Tokens.faceInterface
                font.pixelSize: Math.max(11, Math.round(12 * pane.px))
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
                text: Words.desktopThemesHeading
                color: ink.textStrong
                font.family: Tokens.faceInterface
                font.pixelSize: Math.max(20, Math.round(Tokens.fontTitle * pane.px))
                font.weight: Tokens.weightTitle
            }

            Text {
                text: Words.desktopThemesSubtitle
                color: ink.muted
                font.family: Tokens.faceInterface
                font.pixelSize: Math.max(11, Math.round(12 * pane.px))
            }
        }

        RowLayout {
            spacing: Math.round(6 * pane.px)
            Repeater {
                model: Themes.kinds
                delegate: Rectangle {
                    id: kBtn
                    required property string modelData
                    readonly property bool active: Themes.kind === kBtn.modelData
                    activeFocusOnTab: pane.showingThemes
                    Accessible.role: Accessible.Button
                    Accessible.name: kBtn.modelData
                    height: Math.round(28 * pane.px)
                    radius: height / 2
                    color: kBtn.active ? ink.textStrong : ink.glass
                    border.width: kBtn.activeFocus ? 2 : 1
                    border.color: kBtn.activeFocus ? ink.corona : (kBtn.active ? ink.textStrong : ink.hairline)
                    implicitWidth: kTxt.implicitWidth + Math.round(18 * pane.px)

                    Text {
                        id: kTxt
                        anchors.centerIn: parent
                        text: kBtn.modelData
                        color: kBtn.active ? ink.surface : ink.text
                        font.family: Tokens.faceInterface
                        font.pixelSize: Math.max(11, Math.round(12 * pane.px))
                        font.weight: Tokens.weightTitle
                    }

                    Keys.onPressed: (event) => {
                        if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) {
                            event.accepted = true
                            Actions.themesSetKind(kBtn.modelData)
                        }
                    }

                    TapHandler {
                        onTapped: Actions.themesSetKind(kBtn.modelData)
                    }
                }
            }
        }
    }

    EdgeFade {
        Layout.fillWidth: true
        Layout.fillHeight: true
        fadeTop: !themesList.atYBeginning
        fadeBottom: !themesList.atYEnd
        length: Math.round(14 * pane.px)

        ListView {
            id: themesList
            objectName: "eclipseDesktopThemesRows"
            anchors.fill: parent
            clip: true
            spacing: Math.round(8 * pane.px)
            model: Themes.rows
            readonly property bool fadeTop: !atYBeginning
            readonly property bool fadeBottom: !atYEnd

            delegate: Rectangle {
                id: themeRow
                required property int index
                required property string id
                required property string label
                required property string value
                required property bool steps
                required property bool active
                required property string badge
                readonly property bool focused: Themes.focused === themeRow.index
                activeFocusOnTab: pane.showingThemes
                Accessible.role: Accessible.Button
                Accessible.name: themeRow.label
                width: themesList.width
                height: Math.round(58 * pane.px)
                radius: Math.round(10 * pane.px)
                color: themeRow.focused ? ink.glowWeak : ink.surfaceRaised
                border.width: themeRow.activeFocus ? 2 : (themeRow.focused ? 1.5 : 1)
                border.color: (themeRow.focused || themeRow.activeFocus) ? ink.corona : ink.hairline

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: Math.round(14 * pane.px)
                    anchors.rightMargin: Math.round(14 * pane.px)
                    spacing: Math.round(10 * pane.px)

                    Text {
                        Layout.fillWidth: true
                        text: themeRow.label
                        elide: Text.ElideRight
                        color: ink.textStrong
                        font.family: Tokens.faceInterface
                        font.pixelSize: Math.max(12, Math.round(14 * pane.px))
                        font.weight: Tokens.weightTitle
                    }

                    Rectangle {
                        visible: themeRow.badge.length > 0
                        Layout.preferredHeight: Math.round(22 * pane.px)
                        radius: height / 2
                        color: ink.glass
                        border.width: 1
                        border.color: ink.hairline
                        implicitWidth: thBadgeTxt.implicitWidth + Math.round(14 * pane.px)

                        Text {
                            id: thBadgeTxt
                            anchors.centerIn: parent
                            text: themeRow.badge
                            color: ink.muted
                            font.family: Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(10.5 * pane.px))
                        }
                    }

                    Text {
                        visible: !themeRow.active && themeRow.value.length > 0
                        text: themeRow.value
                        color: ink.muted
                        font.family: Tokens.faceCode
                        font.pixelSize: Math.max(11, Math.round(12 * pane.px))
                    }

                    Rectangle {
                        activeFocusOnTab: pane.showingThemes
                        Accessible.role: Accessible.Button
                        Accessible.name: themeRow.steps ? themeRow.value : Words.desktopUseThemeLabel
                        Layout.preferredHeight: Math.round(28 * pane.px)
                        radius: height / 2
                        color: themeRow.active ? ink.surfaceRaised : ink.accent
                        border.width: activeFocus ? 2 : (themeRow.active ? 1 : 0)
                        border.color: ink.corona
                        implicitWidth: themeRow.steps ? Math.round(28 * pane.px) : useThemeTxt.implicitWidth + Math.round(18 * pane.px)

                        Text {
                            id: useThemeTxt
                            visible: !themeRow.steps
                            anchors.centerIn: parent
                            text: themeRow.active ? Words.desktopInUseLabel : Words.desktopUseThemeLabel
                            color: themeRow.active ? ink.textStrong : ink.overAccent
                            font.family: Tokens.faceInterface
                            font.pixelSize: Math.max(11, Math.round(12 * pane.px))
                            font.weight: Tokens.weightTitle
                        }

                        DesktopGlyph {
                            visible: themeRow.steps
                            anchors.centerIn: parent
                            width: Math.round(12 * pane.px)
                            height: width
                            kind: 4
                            color: themeRow.active ? ink.textStrong : ink.overAccent
                        }

                        Keys.onPressed: (event) => {
                            if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) {
                                event.accepted = true
                                Actions.themesFocus(themeRow.index)
                                if (themeRow.steps) Actions.themesStep(themeRow.index, 1); else Actions.themesUse(themeRow.id)
                            }
                        }

                        TapHandler {
                            onTapped: {
                                Actions.themesFocus(themeRow.index)
                                if (themeRow.steps) Actions.themesStep(themeRow.index, 1); else Actions.themesUse(themeRow.id)
                            }
                        }
                    }
                }

                Keys.onPressed: (event) => {
                    if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) {
                        event.accepted = true
                        Actions.themesFocus(themeRow.index)
                    }
                }

                TapHandler {
                    onTapped: Actions.themesFocus(themeRow.index)
                }
            }
        }
    }
}
