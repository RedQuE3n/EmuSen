pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Shapes
import EmuSen.Theme
import "desktop"

// Left Settings & Tools navigation rail for Eclipse Desktop Settings.
Rectangle {
    id: rail
    objectName: "eclipseDesktopSettingsRail"
    required property real px
    required property bool showingThemes
    required property string toolsSectionKey

    visible: Workspace.sidebarOpen
    Layout.fillHeight: true
    Layout.preferredWidth: Math.round(248 * rail.px)
    color: ink.railSurface
    border.width: 1
    border.color: ink.hairline

    DesktopInk {
        id: ink
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Math.round(14 * rail.px)
        spacing: Math.round(10 * rail.px)

        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: Math.round(32 * rail.px)
            radius: Math.round(7 * rail.px)
            color: ink.inputSurface
            border.width: 1
            border.color: filterField.activeFocus ? ink.corona : ink.hairline

            TextField {
                id: filterField
                objectName: "eclipseDesktopSettingsFilterInput"
                anchors.fill: parent
                leftPadding: Math.round(10 * rail.px)
                rightPadding: Math.round(10 * rail.px)
                topPadding: 0
                bottomPadding: 0
                verticalAlignment: TextInput.AlignVCenter
                color: ink.textStrong
                placeholderTextColor: ink.dim
                placeholderText: Words.desktopSettingsFilterPlaceholder
                font.family: Tokens.faceInterface
                font.pixelSize: Math.max(11, Math.round(12 * rail.px))
                text: Settings.filter
                background: Item {}
                signal syncModelText()
                onSyncModelText: if (text !== Settings.filter) text = Settings.filter
                onTextChanged: if (text !== Settings.filter) Actions.settingsSetFilter(text)
                Connections {
                    target: Settings
                    function onShown() { filterField.syncModelText() }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            Text {
                Layout.fillWidth: true
                text: Words.desktopSettingsHeading
                color: ink.muted
                font.family: Tokens.faceInterface
                font.pixelSize: Math.max(10, Math.round(11 * rail.px))
                font.weight: Tokens.weightWordmark
                font.letterSpacing: 1.1
            }
            Text {
                text: String(Settings.sectionKeys.indexOf(rail.toolsSectionKey) >= 0 ? Settings.sections.length - 1 : Settings.sections.length)
                color: ink.dim
                font.family: Tokens.faceCode
                font.pixelSize: Math.max(10, Math.round(11 * rail.px))
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: Math.round(3 * rail.px)

            Repeater {
                model: Settings.sections
                delegate: Rectangle {
                    id: secBtn
                    required property int index
                    required property string modelData
                    readonly property bool isToolsSection: (Settings.sectionKeys[secBtn.index] ?? "") === rail.toolsSectionKey
                    readonly property bool current: !rail.showingThemes && Settings.section === secBtn.index
                    readonly property string badgeWord: Settings.sectionBadges[secBtn.index] ?? ""
                    visible: !secBtn.isToolsSection
                    activeFocusOnTab: !secBtn.isToolsSection
                    Accessible.role: Accessible.Button
                    Accessible.name: secBtn.modelData
                    Layout.fillWidth: true
                    height: secBtn.isToolsSection ? 0 : Math.round(34 * rail.px)
                    radius: Math.round(8 * rail.px)
                    color: secBtn.current ? ink.textStrong : secHover.hovered ? ink.surfaceRaised : "transparent"
                    border.width: secBtn.activeFocus ? 2 : (secBtn.current ? 1 : 0)
                    border.color: secBtn.activeFocus ? ink.corona : ink.coronaSoft

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: Math.round(10 * rail.px)
                        anchors.rightMargin: Math.round(10 * rail.px)
                        spacing: Math.round(8 * rail.px)

                        Image {
                            Layout.preferredWidth: Math.round(16 * rail.px)
                            Layout.preferredHeight: Layout.preferredWidth
                            source: "../assets/sections.svg"
                            sourceSize: Qt.size(7 * 96, 2 * 96)
                            sourceClipRect: Qt.rect((secBtn.index % 7) * 96, (secBtn.current ? 1 : 0) * 96, 96, 96)
                            smooth: true
                        }

                        Text {
                            Layout.fillWidth: true
                            text: secBtn.modelData
                            color: secBtn.current ? ink.surface : ink.text
                            font.family: Tokens.faceInterface
                            font.pixelSize: Math.max(11, Math.round(13 * rail.px))
                            font.weight: secBtn.current ? Tokens.weightTitle : Tokens.weightSentence
                        }

                        Text {
                            visible: secBtn.badgeWord.length > 0
                            text: secBtn.badgeWord
                            color: secBtn.current ? ink.surface : ink.dim
                            font.family: Tokens.faceCode
                            font.pixelSize: Math.max(10, Math.round(10.5 * rail.px))
                        }
                    }

                    HoverHandler {
                        id: secHover
                    }

                    Keys.onPressed: (event) => {
                        if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) {
                            event.accepted = true
                            Actions.settingsSection(secBtn.index)
                        }
                    }

                    TapHandler {
                        onTapped: Actions.settingsSection(secBtn.index)
                    }
                }
            }
        }

        Rectangle {
            visible: Tools.count > 0
            Layout.fillWidth: true
            Layout.preferredHeight: 1
            color: ink.hairline
        }

        RowLayout {
            visible: Tools.count > 0
            Layout.fillWidth: true
            Text {
                Layout.fillWidth: true
                text: Words.desktopToolsHeading
                color: ink.muted
                font.family: Tokens.faceInterface
                font.pixelSize: Math.max(10, Math.round(11 * rail.px))
                font.weight: Tokens.weightWordmark
                font.letterSpacing: 1.1
            }
            Text {
                text: String(Tools.count)
                color: ink.dim
                font.family: Tokens.faceCode
                font.pixelSize: Math.max(10, Math.round(11 * rail.px))
            }
        }

        ColumnLayout {
            visible: Tools.count > 0
            Layout.fillWidth: true
            spacing: Math.round(3 * rail.px)

            Repeater {
                model: Tools.entries
                delegate: Rectangle {
                    id: toolBtn
                    required property int index
                    required property string key
                    required property string name
                    required property string badge
                    required property string icon
                    required property bool attention
                    readonly property bool isThemes: toolBtn.key === Workspace.themesDoorKey
                    readonly property bool current: rail.showingThemes && toolBtn.isThemes
                    activeFocusOnTab: true
                    Accessible.role: Accessible.Button
                    Accessible.name: toolBtn.name
                    Layout.fillWidth: true
                    height: Math.round(32 * rail.px)
                    radius: Math.round(8 * rail.px)
                    color: toolBtn.current ? ink.textStrong : toolHover.hovered ? ink.surfaceRaised : "transparent"
                    border.width: toolBtn.activeFocus ? 2 : 0
                    border.color: ink.corona

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: Math.round(10 * rail.px)
                        anchors.rightMargin: Math.round(10 * rail.px)
                        spacing: Math.round(8 * rail.px)

                        Item {
                            Layout.preferredWidth: Math.round(15 * rail.px)
                            Layout.preferredHeight: Layout.preferredWidth
                            Shape {
                                width: 24
                                height: 24
                                scale: parent.width / 24
                                transformOrigin: Item.TopLeft
                                preferredRendererType: Shape.CurveRenderer
                                ShapePath {
                                    fillColor: "transparent"
                                    strokeColor: toolBtn.current ? ink.surface : ink.muted
                                    strokeWidth: 1.7
                                    capStyle: ShapePath.RoundCap
                                    joinStyle: ShapePath.RoundJoin
                                    PathSvg { path: toolBtn.icon }
                                }
                            }
                        }

                        Text {
                            Layout.fillWidth: true
                            text: toolBtn.name
                            color: toolBtn.current ? ink.surface : ink.text
                            font.family: Tokens.faceInterface
                            font.pixelSize: Math.max(11, Math.round(12 * rail.px))
                            font.weight: toolBtn.current ? Tokens.weightTitle : Tokens.weightSentence
                        }

                        Rectangle {
                            visible: toolBtn.badge.length > 0
                            Layout.preferredHeight: Math.round(18 * rail.px)
                            radius: height / 2
                            color: toolBtn.attention ? ink.attentionFill : ink.surfaceRaised
                            border.width: 1
                            border.color: toolBtn.attention ? ink.attention : ink.hairline
                            implicitWidth: tBadgeTxt.implicitWidth + Math.round(10 * rail.px)

                            Text {
                                id: tBadgeTxt
                                anchors.centerIn: parent
                                text: toolBtn.badge
                                color: toolBtn.attention ? ink.attention : ink.muted
                                font.family: Tokens.faceCode
                                font.pixelSize: Math.max(9, Math.round(10 * rail.px))
                            }
                        }
                    }

                    HoverHandler {
                        id: toolHover
                    }

                    Keys.onPressed: (event) => {
                        if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) {
                            event.accepted = true
                            if (toolBtn.isThemes) Actions.settingsOpenTool(5); else Actions.toolsOpen(toolBtn.key)
                        }
                    }

                    TapHandler {
                        onTapped: if (toolBtn.isThemes) Actions.settingsOpenTool(5); else Actions.toolsOpen(toolBtn.key)
                    }
                }
            }
        }

        Item {
            Layout.fillHeight: true
        }
    }
}
