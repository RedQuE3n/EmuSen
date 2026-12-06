pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit

// Card 2: Local Cheat Database status, progress bar, and actions (Zone 8).
Rectangle {
    id: dbCardRect
    objectName: "dbCard"
    required property var host

    height: dbCol.implicitHeight + 44 * host.unit
    radius: 22 * host.unit
    color: host.cardColor
    border.width: 1 * host.unit
    border.color: host.hairlineColor

    Column {
        id: dbCol
        x: 24 * dbCardRect.host.unit
        y: 22 * dbCardRect.host.unit
        width: parent.width - 48 * dbCardRect.host.unit
        spacing: 12 * dbCardRect.host.unit

        Item {
            width: parent.width
            height: Math.max(dbTitleLine.height, licenseTagBox.height)

            CardLine {
                id: dbTitleLine
                anchors.left: parent.left
                y: (parent.height - height) / 2
                unit: dbCardRect.host.unit
                boardLine: true
                text: dbCardRect.host.dbCard?.title ?? ""
                size: 21
                weight: Font.DemiBold
                color: dbCardRect.host.inkColor
            }

            Rectangle {
                id: licenseTagBox
                anchors.right: parent.right
                y: (parent.height - height) / 2
                width: licenseTagLine.implicitWidth + 20 * dbCardRect.host.unit
                height: licenseTagLine.implicitHeight + 8 * dbCardRect.host.unit
                radius: 11 * dbCardRect.host.unit
                color: dbCardRect.host.raisedColor
                border.width: 1 * dbCardRect.host.unit
                border.color: dbCardRect.host.hairlineColor

                CardLine {
                    id: licenseTagLine
                    anchors.centerIn: parent
                    unit: dbCardRect.host.unit
                    boardLine: true
                    text: dbCardRect.host.dbCard?.attributionTag ?? ""
                    family: Kit.Tokens.faceCode
                    size: 12.5
                    color: dbCardRect.host.mutedColor
                }
            }
        }

        Rectangle {
            id: dbProgressTrack
            width: parent.width
            height: 8 * dbCardRect.host.unit
            radius: 4 * dbCardRect.host.unit
            color: dbCardRect.host.hairlineColor
            clip: true

            Rectangle {
                visible: !dbCardRect.host.tool.busy || dbCardRect.host.tool.progress >= 0
                width: parent.width * Math.max(0, Math.min(1, dbCardRect.host.tool.busy ? dbCardRect.host.tool.progress : (dbCardRect.host.dbCard?.meterPct ?? 0)))
                height: parent.height
                radius: 4 * dbCardRect.host.unit
                color: dbCardRect.host.coronaColor
            }

            Rectangle {
                id: dbIndeterminateBar
                visible: dbCardRect.host.tool.busy && dbCardRect.host.tool.progress < 0
                width: parent.width * 0.32
                height: parent.height
                radius: 4 * dbCardRect.host.unit
                color: dbCardRect.host.coronaColor
                SequentialAnimation on x {
                    running: dbIndeterminateBar.visible
                    loops: Animation.Infinite
                    NumberAnimation { from: 0; to: Math.max(0, dbProgressTrack.width - dbIndeterminateBar.width); duration: 900; easing.type: Easing.InOutQuad }
                    NumberAnimation { from: Math.max(0, dbProgressTrack.width - dbIndeterminateBar.width); to: 0; duration: 900; easing.type: Easing.InOutQuad }
                }
            }
        }

        CardLine {
            objectName: "dbLiveProgressText"
            visible: dbCardRect.host.tool.busy && dbCardRect.host.tool.summary.length > 0
            width: parent.width
            unit: dbCardRect.host.unit
            boardLine: true
            text: dbCardRect.host.tool.summary
            family: Kit.Tokens.faceCode
            size: 13
            weight: Font.DemiBold
            color: dbCardRect.host.coronaColor
            elide: Text.ElideRight
        }

        CardLine {
            objectName: "dbBadgeLine"
            visible: (dbCardRect.host.dbCard?.dbBadge ?? "").length > 0
            width: parent.width
            unit: dbCardRect.host.unit
            boardLine: true
            text: dbCardRect.host.dbCard?.dbBadge ?? ""
            family: Kit.Tokens.faceCode
            size: 12.5
            color: dbCardRect.host.coronaColor
        }

        CardLine {
            objectName: "dbCopy"
            width: parent.width
            unit: dbCardRect.host.unit
            boardLine: true
            boardLineHeight: 22.5
            text: dbCardRect.host.dbCard?.copy ?? ""
            size: 15.5
            color: dbCardRect.host.mutedColor
            wrapMode: Text.WordWrap
        }

        CardLine {
            objectName: "dbStatusNote"
            visible: (dbCardRect.host.dbCard?.statusNote ?? "").length > 0
            width: parent.width
            unit: dbCardRect.host.unit
            boardLine: true
            text: dbCardRect.host.dbCard?.statusNote ?? ""
            size: 13.5
            weight: Font.Medium
            color: dbCardRect.host.coronaColor
            wrapMode: Text.WordWrap
        }

        Row {
            id: dbButtonRow
            width: parent.width
            spacing: 10 * dbCardRect.host.unit
            readonly property bool hasBrowse: dbCardRect.host.dbCard?.showBrowse === true
            readonly property bool hasPrune: dbCardRect.host.dbCard?.showPrune === true
            readonly property int visCount: (hasBrowse ? 1 : 0) + 1 + (hasPrune ? 1 : 0)
            readonly property real slotWidth: (parent.width - (visCount - 1) * 10 * dbCardRect.host.unit) / visCount

            CheatsEclipsePillButton {
                id: dbBrowseWrap
                objectName: "dbBrowseButton"
                host: dbCardRect.host
                visible: dbButtonRow.hasBrowse
                fixedWidth: dbButtonRow.slotWidth
                pillHeight: 46 * dbCardRect.host.unit
                focused: dbCardRect.host.zoneCode === 8 && dbCardRect.host.ringAllowed && dbCardRect.host.dbActionCursor === 0
                borderWidth: dbBrowseWrap.focused ? 2 * dbCardRect.host.unit : 1.5 * dbCardRect.host.unit
                label: dbCardRect.host.dbCard?.browseLabel ?? ""
                textSize: 15
                elideLabel: true
                labelInset: 18 * dbCardRect.host.unit
                onActivated: dbCardRect.host.tool.eclipseActCode(3, "")
            }

            CheatsEclipsePillButton {
                id: dbUpdateWrap
                objectName: "dbUpdateButton"
                host: dbCardRect.host
                fixedWidth: dbButtonRow.slotWidth
                pillHeight: 46 * dbCardRect.host.unit
                readonly property bool isDl: dbCardRect.host.dbCard?.downloading === true
                readonly property bool isMissing: !dbButtonRow.hasPrune && !dbUpdateWrap.isDl
                focused: dbCardRect.host.zoneCode === 8 && dbCardRect.host.ringAllowed && dbCardRect.host.dbActionCursor === 1
                fillColor: dbUpdateWrap.isDl ? Qt.alpha(Kit.Tokens.error, 0.16) : (dbUpdateWrap.isMissing ? Kit.Tokens.accent : dbCardRect.host.raisedColor)
                borderWidth: dbUpdateWrap.focused ? 2 * dbCardRect.host.unit : 1.5 * dbCardRect.host.unit
                borderColor: dbUpdateWrap.focused ? dbCardRect.host.coronaColor : (dbUpdateWrap.isDl ? Qt.alpha(Kit.Tokens.error, 0.5) : dbCardRect.host.outlineColor)
                label: dbCardRect.host.dbCard?.updateLabel ?? ""
                textSize: 15
                textColor: dbUpdateWrap.isDl ? Kit.Tokens.error : (dbUpdateWrap.isMissing ? dbCardRect.host.overAccentColor : dbCardRect.host.inkColor)
                elideLabel: true
                labelInset: 18 * dbCardRect.host.unit
                onActivated: dbCardRect.host.tool.eclipseActCode(5, "")
            }

            CheatsEclipsePillButton {
                id: dbPruneWrap
                objectName: "dbPruneButton"
                host: dbCardRect.host
                visible: dbButtonRow.hasPrune
                fixedWidth: dbButtonRow.slotWidth
                pillHeight: 46 * dbCardRect.host.unit
                actionEnabled: dbCardRect.host.dbCard?.canPrune === true
                dimWhenDisabled: true
                focused: dbCardRect.host.zoneCode === 8 && dbCardRect.host.ringAllowed && dbCardRect.host.dbActionCursor === 2 && dbPruneWrap.actionEnabled
                borderWidth: dbPruneWrap.focused ? 2 * dbCardRect.host.unit : 1.5 * dbCardRect.host.unit
                label: dbCardRect.host.dbCard?.pruneLabel ?? ""
                textSize: 15
                elideLabel: true
                labelInset: 18 * dbCardRect.host.unit
                onActivated: dbCardRect.host.tool.eclipseActCode(29, "")
            }
        }
    }
}
