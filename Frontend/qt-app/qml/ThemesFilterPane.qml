pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import EmuSen.Kit as Kit
import EmuSen.App

// Column 1 (Zone 0) of Themes workbench: format, compatibility, licence filters and startup splash pool.
Rectangle {
    id: pane
    objectName: "themesFilterPane"
    required property var host

    radius: 20 * pane.host.px
    color: ThemeInk.glassStrong
    border.width: (pane.host.wb.focusZone === 0 ? 2 : 1) * pane.host.px
    border.color: pane.host.wb.focusZone === 0 ? ThemeInk.coronaSoft : ThemeInk.hairline

    component FilterChip: Rectangle {
        id: chip
        required property var modelData
        required property real labelSize
        signal chosen(string key)
        readonly property bool active: chip.modelData.active === true
        readonly property bool focused: chip.modelData.focused === true
        Layout.fillWidth: true
        Layout.preferredHeight: 34 * pane.host.px
        radius: 10 * pane.host.px
        color: chip.active ? Kit.Tokens.accent : (chip.focused ? ThemeInk.surfaceRaised : "transparent")
        border.width: (chip.focused ? 2.5 : 1) * pane.host.px
        border.color: chip.focused ? Kit.Tokens.coronaColor : "transparent"
        CardLine {
            x: 12 * pane.host.px
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - 20 * pane.host.px
            unit: pane.host.px
            boardLine: true
            text: chip.modelData.label ?? ""
            size: chip.labelSize
            weight: chip.active || chip.focused ? Font.Bold : Font.Normal
            color: chip.active ? Kit.Tokens.overAccent : Kit.Tokens.text
            elide: Text.ElideRight
        }
        TapHandler { onTapped: chip.chosen(chip.modelData.key) }
    }

    Flickable {
        id: filterFlick
        objectName: "themesFilterFlick"
        anchors.fill: parent
        anchors.margins: 16 * pane.host.px
        contentWidth: width
        contentHeight: filterCol.implicitHeight
        clip: true
        readonly property int filterFocusIdx: pane.host.wb.focusZone === 0 ? (pane.host.wb.filterFocus ?? 0) : -1
        onFilterFocusIdxChanged: {
            if (filterFocusIdx < 0 || contentHeight <= height) return
            const target = filterFocusIdx < 3 ? fmtRep.itemAt(filterFocusIdx)
                : filterFocusIdx < 7 ? cmpRep.itemAt(filterFocusIdx - 3)
                : filterFocusIdx < 10 ? licRep.itemAt(filterFocusIdx - 7)
                : splashRow
            if (!target) return
            const pad = 8 * pane.host.px
            const maxY = Math.max(0, contentHeight - height)
            if (target.y - pad < contentY) {
                contentY = Math.max(0, target.y - pad)
            } else if (target.y + target.height + pad > contentY + height) {
                contentY = Math.min(maxY, target.y + target.height + pad - height)
            }
        }

        ColumnLayout {
            id: filterCol
            width: parent.width
            spacing: 6 * pane.host.px

            CardLine {
                unit: pane.host.px
                boardLine: true
                text: pane.host.words.formatHeading ?? ""
                size: 11
                weight: Font.Bold
                spacing: 1.2
                color: Kit.Tokens.muted
            }

            Repeater {
                id: fmtRep
                model: pane.host.wb.formatChips ?? []
                FilterChip {
                    id: fmtChip
                    objectName: "themesFormatChip." + fmtChip.modelData.key
                    labelSize: 14
                    onChosen: (key) => pane.host.themes.setFormatFilter(key)
                }
            }

            Item { Layout.preferredHeight: 6 * pane.host.px }

            CardLine {
                unit: pane.host.px
                boardLine: true
                text: pane.host.words.compatHeading ?? ""
                size: 11
                weight: Font.Bold
                spacing: 1.2
                color: Kit.Tokens.muted
            }

            Repeater {
                id: cmpRep
                model: pane.host.wb.compatChips ?? []
                FilterChip {
                    id: cmpChip
                    objectName: "themesCompatChip." + cmpChip.modelData.key
                    labelSize: 13
                    onChosen: (key) => pane.host.themes.setCompatFilter(key)
                }
            }

            Item { Layout.preferredHeight: 6 * pane.host.px }

            CardLine {
                unit: pane.host.px
                boardLine: true
                text: pane.host.words.licenceHeading ?? ""
                size: 11
                weight: Font.Bold
                spacing: 1.2
                color: Kit.Tokens.muted
            }

            Repeater {
                id: licRep
                model: pane.host.wb.licenceChips ?? []
                FilterChip {
                    id: licChip
                    objectName: "themesLicenceChip." + licChip.modelData.key
                    labelSize: 12
                    onChosen: (key) => pane.host.themes.setLicenceFilter(key)
                }
            }

            Item { Layout.preferredHeight: 8 * pane.host.px }

            CardLine {
                unit: pane.host.px
                boardLine: true
                text: pane.host.words.splashHeading ?? ""
                size: 11
                weight: Font.Bold
                spacing: 1.1
                color: Kit.Tokens.muted
            }

            RowLayout {
                id: splashRow
                Layout.fillWidth: true
                spacing: 8 * pane.host.px
                Repeater {
                    model: pane.host.wb.splashChips ?? []
                    Rectangle {
                        id: spBtn
                        required property var modelData
                        readonly property bool active: spBtn.modelData.active === true
                        readonly property bool focused: spBtn.modelData.focused === true
                        objectName: "themesSplashPool." + spBtn.modelData.key
                        Layout.fillWidth: true
                        Layout.preferredHeight: 36 * pane.host.px
                        radius: 18 * pane.host.px
                        color: spBtn.active ? Kit.Tokens.accent : ThemeInk.glassPill
                        border.width: (spBtn.focused ? 2.5 : 1) * pane.host.px
                        border.color: spBtn.focused ? Kit.Tokens.coronaColor : (spBtn.active ? Kit.Tokens.accent : ThemeInk.hairline)
                        CardLine {
                            anchors.centerIn: parent
                            unit: pane.host.px
                            boardLine: true
                            text: spBtn.modelData.label ?? ""
                            size: 13
                            weight: Font.Bold
                            color: spBtn.active ? Kit.Tokens.overAccent : Kit.Tokens.text
                        }
                        TapHandler { onTapped: pane.host.themes.setSplashPool(spBtn.modelData.key) }
                    }
                }
            }
        }
    }
}
