pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import EmuSen.Kit as Kit
import EmuSen.App

// Column 3 (Zone 2) of Themes workbench: live preview stage, mode switcher, ES-DE axes, and action pills.
Rectangle {
    id: pane
    objectName: "themesInspectorPane"
    required property var host

    radius: 20 * pane.host.px
    color: ThemeInk.glassStrong
    border.width: (pane.host.wb.focusZone === 2 ? 2 : 1) * pane.host.px
    border.color: pane.host.wb.focusZone === 2 ? ThemeInk.coronaSoft : ThemeInk.hairline

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 18 * pane.host.px
        spacing: 12 * pane.host.px

        RowLayout {
            Layout.fillWidth: true
            spacing: 10 * pane.host.px
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2 * pane.host.px
                CardLine {
                    objectName: "themesInspectorName"
                    Layout.fillWidth: true
                    unit: pane.host.px
                    boardLine: true
                    text: pane.host.sel?.name ?? ""
                    size: 21
                    weight: Font.Bold
                    color: Kit.Tokens.text
                    elide: Text.ElideRight
                }
                CardLine {
                    Layout.fillWidth: true
                    unit: pane.host.px
                    boardLine: true
                    text: pane.host.sel?.line ?? ""
                    size: 12.5
                    color: Kit.Tokens.muted
                    elide: Text.ElideRight
                }
            }

            // Home | Gamelist | Splash live preview mode switcher.
            Rectangle {
                objectName: "themesPreviewSwitcher"
                Layout.preferredWidth: switcherRow.implicitWidth + 8 * pane.host.px
                Layout.preferredHeight: 36 * pane.host.px
                radius: 18 * pane.host.px
                color: "transparent"
                border.width: (pane.host.wb.previewModeFocused === true ? 2.5 : 0) * pane.host.px
                border.color: Kit.Tokens.coronaColor

                Row {
                    id: switcherRow
                    anchors.centerIn: parent
                    spacing: 5 * pane.host.px
                    Repeater {
                        model: pane.host.wb.previewChips ?? []
                        Rectangle {
                            id: pvModeBtn
                            required property var modelData
                            readonly property bool active: pvModeBtn.modelData.active === true
                            objectName: "themesPreviewMode." + pvModeBtn.modelData.key
                            width: pvTxt.width + 16 * pane.host.px
                            height: 28 * pane.host.px
                            radius: 14 * pane.host.px
                            color: pvModeBtn.active ? Kit.Tokens.accent : ThemeInk.glassPill
                            border.width: 1 * pane.host.px
                            border.color: pvModeBtn.active ? Kit.Tokens.accent : ThemeInk.hairline
                            CardLine {
                                id: pvTxt
                                anchors.centerIn: parent
                                unit: pane.host.px
                                boardLine: true
                                text: pvModeBtn.modelData.label ?? ""
                                size: 11.5
                                weight: Font.Bold
                                color: pvModeBtn.active ? Kit.Tokens.overAccent : Kit.Tokens.text
                            }
                            TapHandler { onTapped: pane.host.themes.setPreviewView(pvModeBtn.modelData.key) }
                        }
                    }
                }
            }
        }

        // Live Preview Stage (click or A opens Fullscreen Theme Preview Modal).
        Rectangle {
            objectName: "themesLivePreview"
            Layout.fillWidth: true
            Layout.preferredHeight: 232 * pane.host.px
            radius: 15 * pane.host.px
            color: Kit.Tokens.surface
            border.width: (pane.host.wb.previewStageFocused === true ? 3 : 1.5) * pane.host.px
            border.color: pane.host.wb.previewStageFocused === true ? Kit.Tokens.coronaColor : ThemeInk.coronaSoft
            clip: true

            Image {
                anchors.fill: parent
                visible: pane.host.wb.isHomePreview !== false && (pane.host.sel?.preview ?? "").length > 0
                source: pane.host.sel?.preview ?? ""
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
                smooth: true
            }

            Item {
                anchors.fill: parent
                visible: pane.host.wb.isHomePreview !== false && (pane.host.sel?.preview ?? "").length === 0
                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 16 * pane.host.px
                    spacing: 10 * pane.host.px
                    CardLine {
                        unit: pane.host.px
                        boardLine: true
                        text: pane.host.sel?.previewHeading ?? ""
                        size: 13
                        weight: Font.Bold
                        color: pane.host.sel?.accent ?? Kit.Tokens.coronaColor
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        spacing: 14 * pane.host.px
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 6 * pane.host.px
                            CardLine {
                                unit: pane.host.px
                                boardLine: true
                                text: pane.host.words.libraryPreview ?? ""
                                size: 19
                                weight: Font.Bold
                                color: Kit.Tokens.text
                            }
                            CardLine {
                                Layout.fillWidth: true
                                unit: pane.host.px
                                boardLine: true
                                text: pane.host.sel?.previewSub ?? ""
                                size: 12.5
                                color: Kit.Tokens.muted
                                elide: Text.ElideRight
                            }
                            Rectangle {
                                Layout.preferredWidth: 108 * pane.host.px
                                Layout.preferredHeight: 28 * pane.host.px
                                radius: 14 * pane.host.px
                                color: Kit.Tokens.accent
                                CardLine {
                                    anchors.centerIn: parent
                                    unit: pane.host.px
                                    boardLine: true
                                    text: pane.host.words.resumePlay ?? ""
                                    size: 12
                                    weight: Font.Bold
                                    color: Kit.Tokens.overAccent
                                }
                            }
                        }
                        Rectangle {
                            Layout.preferredWidth: 176 * pane.host.px
                            Layout.fillHeight: true
                            radius: 10 * pane.host.px
                            color: ThemeInk.surfaceRaised
                            border.width: 1 * pane.host.px
                            border.color: pane.host.sel?.accent ?? ThemeInk.hairline
                            CardLine {
                                anchors.centerIn: parent
                                unit: pane.host.px
                                boardLine: true
                                text: pane.host.words.livePreview ?? ""
                                size: 13.5
                                weight: Font.DemiBold
                                color: Kit.Tokens.text
                            }
                        }
                    }
                }
            }

            Item {
                objectName: "themesPreviewGamelistStage"
                anchors.fill: parent
                visible: pane.host.wb.isGamelistPreview === true
                RowLayout {
                    anchors.fill: parent
                    anchors.margins: 16 * pane.host.px
                    spacing: 12 * pane.host.px
                    ColumnLayout {
                        Layout.preferredWidth: 176 * pane.host.px
                        Layout.fillHeight: true
                        spacing: 6 * pane.host.px
                        Repeater {
                            model: 5
                            Rectangle {
                                required property int index
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                radius: 7 * pane.host.px
                                color: index === 0 ? Kit.Tokens.accent : ThemeInk.surfaceRaised
                            }
                        }
                    }
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        radius: 10 * pane.host.px
                        color: ThemeInk.surfaceRaised
                        border.width: 1 * pane.host.px
                        border.color: pane.host.sel?.accent ?? ThemeInk.hairline
                        CardLine {
                            anchors.centerIn: parent
                            unit: pane.host.px
                            boardLine: true
                            text: pane.host.sel?.gamelistCaption ?? ""
                            size: 13.5
                            color: Kit.Tokens.text
                        }
                    }
                }
            }

            Item {
                objectName: "themesPreviewSplashStage"
                anchors.fill: parent
                visible: pane.host.wb.isSplashPreview === true
                Column {
                    anchors.centerIn: parent
                    spacing: 10 * pane.host.px
                    Rectangle {
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: 78 * pane.host.px
                        height: 78 * pane.host.px
                        radius: 39 * pane.host.px
                        color: Kit.Tokens.surface
                        border.width: 3 * pane.host.px
                        border.color: Kit.Tokens.coronaColor
                    }
                    CardLine {
                        anchors.horizontalCenter: parent.horizontalCenter
                        unit: pane.host.px
                        boardLine: true
                        text: pane.host.wb.splashCaption ?? ""
                        size: 15
                        weight: Font.Bold
                        color: Kit.Tokens.text
                    }
                }
            }

            // Expand hint chip in bottom-right of preview stage.
            Rectangle {
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                anchors.margins: 10 * pane.host.px
                width: expandHintTxt.width + 18 * pane.host.px
                height: 24 * pane.host.px
                radius: 12 * pane.host.px
                color: ThemeInk.glassStrong
                border.width: 1 * pane.host.px
                border.color: ThemeInk.coronaSoft
                CardLine {
                    id: expandHintTxt
                    anchors.centerIn: parent
                    unit: pane.host.px
                    boardLine: true
                    text: pane.host.words.fullPreview ?? ""
                    size: 11
                    weight: Font.Bold
                    color: Kit.Tokens.coronaColor
                }
            }

            TapHandler { onTapped: pane.host.themes.openPreviewModal() }
        }

        CardLine {
            unit: pane.host.px
            boardLine: true
            text: pane.host.words.axesHeading ?? ""
            size: 11.5
            weight: Font.Bold
            spacing: 1.2
            color: Kit.Tokens.muted
        }

        GridLayout {
            Layout.fillWidth: true
            columns: 2
            columnSpacing: 8 * pane.host.px
            rowSpacing: 8 * pane.host.px

            Repeater {
                model: pane.host.wb.axes ?? []
                Rectangle {
                    id: axisBox
                    required property var modelData
                    readonly property bool isFoc: axisBox.modelData.focused === true
                    objectName: "themesAxis." + (axisBox.modelData.index ?? 0)
                    Layout.fillWidth: true
                    Layout.preferredHeight: 40 * pane.host.px
                    radius: 10 * pane.host.px
                    color: axisBox.isFoc ? Kit.Tokens.surfaceRaised : ThemeInk.surfaceRaised
                    border.width: (axisBox.isFoc ? 2.5 : 1) * pane.host.px
                    border.color: axisBox.isFoc ? Kit.Tokens.coronaColor : (axisBox.modelData.editable ? ThemeInk.coronaSoft : ThemeInk.hairline)
                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10 * pane.host.px
                        anchors.rightMargin: 10 * pane.host.px
                        spacing: 6 * pane.host.px
                        CardLine {
                            unit: pane.host.px
                            boardLine: true
                            text: axisBox.modelData.label ?? ""
                            size: 12.5
                            color: ThemeInk.dim
                        }
                        Item { Layout.fillWidth: true }
                        CardLine {
                            Layout.maximumWidth: 124 * pane.host.px
                            unit: pane.host.px
                            boardLine: true
                            text: axisBox.modelData.displayValue ?? ""
                            size: 12.5
                            weight: Font.Bold
                            color: Kit.Tokens.coronaColor
                            elide: Text.ElideRight
                        }
                    }
                    TapHandler {
                        enabled: axisBox.modelData.editable === true
                        onTapped: pane.host.themes.stepAxis(axisBox.modelData.index ?? 0, 1)
                    }
                }
            }
        }

        // Live download progress bar (when downloading/extracting a catalog theme).
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 6 * pane.host.px
            radius: 3 * pane.host.px
            color: ThemeInk.track
            visible: pane.host.wb.installing === true
            Rectangle {
                width: parent.width * Math.max(0.08, Math.min(1.0, (pane.host.wb.installProgress ?? 0) / 100.0))
                height: parent.height
                radius: parent.radius
                color: Kit.Tokens.accent
            }
        }

        CardLine {
            objectName: "themesInspectorFindings"
            Layout.fillWidth: true
            unit: pane.host.px
            boardLine: true
            text: (pane.host.wb.notice ?? "").length > 0 ? pane.host.wb.notice : (pane.host.sel?.findings ?? "")
            size: 13
            color: Kit.Tokens.muted
            wrapMode: Text.WordWrap
            maximumLineCount: 3
            elide: Text.ElideRight
        }

        Item { Layout.fillHeight: true }

        // Inspector secondary action row: Full Preview + Verify Clean.
        RowLayout {
            Layout.fillWidth: true
            spacing: 10 * pane.host.px

            Rectangle {
                objectName: "themesFullPreviewBtn"
                Layout.fillWidth: true
                Layout.preferredHeight: 40 * pane.host.px
                radius: 20 * pane.host.px
                color: ThemeInk.glassPill
                border.width: (pane.host.wb.fullPreviewFocused === true ? 2.5 : 1) * pane.host.px
                border.color: pane.host.wb.fullPreviewFocused === true ? Kit.Tokens.coronaColor : ThemeInk.hairline
                CardLine {
                    anchors.centerIn: parent
                    unit: pane.host.px
                    boardLine: true
                    text: pane.host.words.fullPreview ?? ""
                    size: 14
                    weight: Font.DemiBold
                    color: Kit.Tokens.text
                }
                TapHandler { onTapped: pane.host.themes.openPreviewModal() }
            }

            Rectangle {
                objectName: "themesVerifyBtn"
                visible: pane.host.sel?.installed === true
                Layout.fillWidth: true
                Layout.preferredHeight: 40 * pane.host.px
                radius: 20 * pane.host.px
                color: ThemeInk.glassPill
                border.width: (pane.host.wb.verifyFocused === true ? 2.5 : 1) * pane.host.px
                border.color: pane.host.wb.verifyFocused === true ? Kit.Tokens.coronaColor : ThemeInk.hairline
                CardLine {
                    anchors.centerIn: parent
                    unit: pane.host.px
                    boardLine: true
                    text: pane.host.words.verifyClean ?? ""
                    size: 14
                    weight: Font.DemiBold
                    color: Kit.Tokens.text
                }
                TapHandler {
                    onTapped: if (pane.host.sel) pane.host.themes.check(pane.host.sel.id ?? "")
                }
            }
        }

        // Inspector primary CTA row: Apply Theme / Download & Install + Open Themes Folder.
        RowLayout {
            Layout.fillWidth: true
            spacing: 10 * pane.host.px

            Rectangle {
                objectName: "themesApplyBtn"
                Layout.fillWidth: true
                Layout.preferredHeight: 46 * pane.host.px
                radius: 23 * pane.host.px
                color: Kit.Tokens.accent
                border.width: (pane.host.wb.primaryFocused === true ? 3 : 0) * pane.host.px
                border.color: Kit.Tokens.coronaColor
                CardLine {
                    anchors.centerIn: parent
                    unit: pane.host.px
                    boardLine: true
                    text: pane.host.sel?.primaryActionLabel ?? ""
                    size: 15.5
                    weight: Font.Bold
                    color: Kit.Tokens.overAccent
                }
                TapHandler {
                    onTapped: pane.host.themes.primaryAction()
                }
            }

            Rectangle {
                objectName: "themesOpenFolderBtn"
                Layout.preferredWidth: openFldTxt.width + 26 * pane.host.px
                Layout.preferredHeight: 46 * pane.host.px
                radius: 23 * pane.host.px
                color: ThemeInk.glassPill
                border.width: (pane.host.wb.openFolderFocused === true ? 2.5 : 1) * pane.host.px
                border.color: pane.host.wb.openFolderFocused === true ? Kit.Tokens.coronaColor : ThemeInk.hairline
                CardLine {
                    id: openFldTxt
                    anchors.centerIn: parent
                    unit: pane.host.px
                    boardLine: true
                    text: pane.host.words.openFolder ?? ""
                    size: 13.5
                    weight: Font.DemiBold
                    color: Kit.Tokens.text
                }
                TapHandler { onTapped: pane.host.themes.openThemesFolder() }
            }
        }
    }
}
