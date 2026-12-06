pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit

// 3-column browse workbench: systems sidebar, archive list, and .cht preview + import bar.
Row {
    id: bodyRow
    required property var host
    required property var browseModel

    readonly property int browseSysCursor: bodyRow.host.browseSysCursor
    readonly property int browseFileCursor: bodyRow.host.browseFileCursor
    readonly property int browseCursor: bodyRow.host.browseCursor
    onBrowseSysCursorChanged: {
        if (bodyRow.browseSysCursor >= 0 && bodyRow.browseSysCursor < browseSysList.count)
            browseSysList.positionViewAtIndex(bodyRow.browseSysCursor, ListView.Contain)
    }
    onBrowseFileCursorChanged: {
        if (bodyRow.browseFileCursor >= 0 && bodyRow.browseFileCursor < browseFilesList.count)
            browseFilesList.positionViewAtIndex(bodyRow.browseFileCursor, ListView.Contain)
    }
    onBrowseCursorChanged: {
        if (bodyRow.browseCursor >= 0 && bodyRow.browseCursor < bodyRow.browseModel.count)
            browseListView.positionViewAtIndex(bodyRow.browseCursor, ListView.Contain)
    }

    component TrackedListView: ListView {
        id: tracked
        property int targetFocusIndex: -1
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        Binding {
            target: tracked
            property: "currentIndex"
            value: tracked.targetFocusIndex
        }
        onCountChanged: {
            if (tracked.currentIndex !== tracked.targetFocusIndex) tracked.currentIndex = tracked.targetFocusIndex
            if (tracked.targetFocusIndex >= 0) tracked.positionViewAtIndex(tracked.targetFocusIndex, ListView.Contain)
        }
        onCurrentIndexChanged: {
            if (tracked.currentIndex !== tracked.targetFocusIndex) tracked.currentIndex = tracked.targetFocusIndex
            if (tracked.targetFocusIndex >= 0) tracked.positionViewAtIndex(tracked.targetFocusIndex, ListView.Contain)
        }
    }

    spacing: 16 * host.unit

    Rectangle {
        width: 300 * bodyRow.host.unit
        height: parent.height
        radius: 16 * bodyRow.host.unit
        color: bodyRow.host.groundColor
        border.width: 1 * bodyRow.host.unit
        border.color: bodyRow.host.hairlineColor

        TrackedListView {
            id: browseSysList
            objectName: "browseSystemsList"
            anchors.fill: parent
            anchors.margins: 10 * bodyRow.host.unit
            spacing: 4 * bodyRow.host.unit
            targetFocusIndex: bodyRow.host.browseSysCursor >= 0 && bodyRow.host.browseSysCursor < browseSysList.count ? bodyRow.host.browseSysCursor : -1
            model: bodyRow.host.view?.browseSystems ?? []
            delegate: Rectangle {
                id: sysPill
                required property var modelData
                width: browseSysList.width
                height: 40 * bodyRow.host.unit
                radius: 10 * bodyRow.host.unit
                color: (sysPill.modelData.active === true) ? Kit.Tokens.accent : (sysPill.modelData.focused === true ? bodyRow.host.raisedColor : bodyRow.host.transparentColor)
                border.width: (sysPill.modelData.focused === true) ? 1.5 * bodyRow.host.unit : 0
                border.color: bodyRow.host.coronaColor
                Kit.FocusRing {
                    anchors.fill: parent
                    visible: bodyRow.host.browseZone === 0 && sysPill.modelData.focused === true
                    radius: 10 * bodyRow.host.unit
                    gap: 2 * bodyRow.host.unit
                    thickness: 2 * bodyRow.host.unit
                    glowColor: Kit.Tokens.glowColor
                    glowBlur: 18 * bodyRow.host.unit
                    glowSpread: 3 * bodyRow.host.unit
                    pixelScale: bodyRow.host.pixelScale
                }
                CardLine {
                    x: 12 * bodyRow.host.unit
                    y: (parent.height - height) / 2
                    width: parent.width - sysCnt.width - 30 * bodyRow.host.unit
                    unit: bodyRow.host.unit
                    boardLine: true
                    text: sysPill.modelData.label ?? ""
                    size: 14
                    weight: (sysPill.modelData.active === true) ? Font.DemiBold : Font.Normal
                    color: (sysPill.modelData.active === true) ? Kit.Tokens.overAccent : bodyRow.host.inkColor
                    elide: Text.ElideRight
                }
                CardLine {
                    id: sysCnt
                    anchors.right: parent.right
                    anchors.rightMargin: 10 * bodyRow.host.unit
                    y: (parent.height - height) / 2
                    unit: bodyRow.host.unit
                    boardLine: true
                    text: sysPill.modelData.countText ?? ""
                    family: Kit.Tokens.faceCode
                    size: 12
                    color: (sysPill.modelData.active === true) ? Kit.Tokens.overAccent : bodyRow.host.mutedColor
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: bodyRow.host.tool.eclipseActCode(14, sysPill.modelData.folder ?? "")
                }
            }
        }
    }

    Rectangle {
        width: 440 * bodyRow.host.unit
        height: parent.height
        radius: 16 * bodyRow.host.unit
        color: bodyRow.host.groundColor
        border.width: 1 * bodyRow.host.unit
        border.color: bodyRow.host.hairlineColor

        TrackedListView {
            id: browseFilesList
            objectName: "browseFilesList"
            anchors.fill: parent
            anchors.margins: 10 * bodyRow.host.unit
            spacing: 6 * bodyRow.host.unit
            targetFocusIndex: bodyRow.host.browseFileCursor >= 0 && bodyRow.host.browseFileCursor < browseFilesList.count ? bodyRow.host.browseFileCursor : -1
            model: bodyRow.host.view?.browseFiles ?? []
            delegate: Rectangle {
                id: fileRow
                required property var modelData
                readonly property bool isSel: fileRow.modelData.selected === true
                readonly property bool isFoc: fileRow.modelData.focused === true
                width: browseFilesList.width
                height: 62 * bodyRow.host.unit
                radius: 12 * bodyRow.host.unit
                color: (fileRow.isSel || fileRow.isFoc) ? bodyRow.host.raisedColor : bodyRow.host.cardColor
                border.width: (fileRow.isSel || fileRow.isFoc) ? 1.5 * bodyRow.host.unit : 1 * bodyRow.host.unit
                border.color: (fileRow.isSel || fileRow.isFoc) ? bodyRow.host.coronaColor : bodyRow.host.hairlineColor
                Kit.FocusRing {
                    anchors.fill: parent
                    visible: bodyRow.host.browseZone === 1 && fileRow.isFoc
                    radius: 12 * bodyRow.host.unit
                    gap: 2 * bodyRow.host.unit
                    thickness: 2 * bodyRow.host.unit
                    glowColor: Kit.Tokens.glowColor
                    glowBlur: 18 * bodyRow.host.unit
                    glowSpread: 3 * bodyRow.host.unit
                    pixelScale: bodyRow.host.pixelScale
                }
                Column {
                    x: 14 * bodyRow.host.unit
                    y: (parent.height - height) / 2
                    width: parent.width - fileBadge.width - 36 * bodyRow.host.unit
                    spacing: 3 * bodyRow.host.unit
                    CardLine {
                        width: parent.width
                        unit: bodyRow.host.unit
                        boardLine: true
                        text: fileRow.modelData.title ?? ""
                        size: 15
                        weight: Font.DemiBold
                        color: bodyRow.host.inkColor
                        elide: Text.ElideRight
                    }
                    CardLine {
                        width: parent.width
                        unit: bodyRow.host.unit
                        boardLine: true
                        text: fileRow.modelData.systemFolder ?? ""
                        size: 12
                        color: bodyRow.host.mutedColor
                        elide: Text.ElideRight
                    }
                }
                Rectangle {
                    id: fileBadge
                    anchors.right: parent.right
                    anchors.rightMargin: 12 * bodyRow.host.unit
                    y: (parent.height - height) / 2
                    width: fileBadgeTxt.width + 18 * bodyRow.host.unit
                    height: 26 * bodyRow.host.unit
                    radius: 13 * bodyRow.host.unit
                    color: (fileRow.modelData.matched === true) ? Qt.alpha(Kit.Tokens.success, 0.16) : bodyRow.host.groundColor
                    border.width: 1 * bodyRow.host.unit
                    border.color: bodyRow.host.outlineColor
                    CardLine {
                        id: fileBadgeTxt
                        anchors.centerIn: parent
                        unit: bodyRow.host.unit
                        boardLine: true
                        text: fileRow.modelData.badgeWords ?? ""
                        size: 12
                        weight: Font.DemiBold
                        color: (fileRow.modelData.matched === true) ? Kit.Tokens.success : bodyRow.host.mutedColor
                    }
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: bodyRow.host.tool.eclipseActCode(17, fileRow.modelData.indexKey ?? "")
                }
            }
        }
    }

    Item {
        width: parent.width - 772 * bodyRow.host.unit
        height: parent.height

        Column {
            anchors.fill: parent
            spacing: 12 * bodyRow.host.unit

            Rectangle {
                width: parent.width
                height: 52 * bodyRow.host.unit
                radius: 14 * bodyRow.host.unit
                color: bodyRow.host.groundColor
                border.width: 1 * bodyRow.host.unit
                border.color: bodyRow.host.hairlineColor

                Row {
                    anchors.left: parent.left
                    anchors.leftMargin: 14 * bodyRow.host.unit
                    anchors.right: targetActionRow.left
                    anchors.rightMargin: 12 * bodyRow.host.unit
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 10 * bodyRow.host.unit
                    CardLine {
                        id: targetPrefixLine
                        unit: bodyRow.host.unit
                        boardLine: true
                        text: bodyRow.host.view?.browseTargetLabel ?? ""
                        size: 14
                        color: bodyRow.host.mutedColor
                    }
                    CardLine {
                        objectName: "browseTargetTitle"
                        width: Math.max(80 * bodyRow.host.unit, parent.width - targetPrefixLine.width - 10 * bodyRow.host.unit)
                        unit: bodyRow.host.unit
                        boardLine: true
                        text: bodyRow.host.view?.browseTargetSummary ?? ""
                        size: 15
                        weight: Font.DemiBold
                        color: bodyRow.host.inkColor
                        elide: Text.ElideRight
                    }
                }

                Row {
                    id: targetActionRow
                    anchors.right: parent.right
                    anchors.rightMargin: 12 * bodyRow.host.unit
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 8 * bodyRow.host.unit

                    CheatsEclipsePillButton {
                        id: targetPillBtn
                        objectName: "browseTargetPill"
                        host: bodyRow.host
                        visible: bodyRow.host.view?.browseTargetMulti === true
                        pillHeight: 32 * bodyRow.host.unit
                        horizontalPadding: 20 * bodyRow.host.unit
                        focused: bodyRow.host.browseZone === 4
                        borderWidth: targetPillBtn.focused ? 1.5 * bodyRow.host.unit : 1 * bodyRow.host.unit
                        ringGap: 2 * bodyRow.host.unit
                        ringBlur: 18 * bodyRow.host.unit
                        ringSpread: 3 * bodyRow.host.unit
                        label: bodyRow.host.view?.browseNextGameLabel ?? ""
                        textSize: 13
                        textWeight: Font.Normal
                        onActivated: bodyRow.host.tool.eclipseActCode(25, "")
                    }

                    CheatsEclipsePillButton {
                        id: selectAllBtn
                        objectName: "browseSelectAllBtn"
                        host: bodyRow.host
                        pillHeight: 32 * bodyRow.host.unit
                        horizontalPadding: 20 * bodyRow.host.unit
                        focused: bodyRow.host.browseZone === 5
                        borderWidth: selectAllBtn.focused ? 1.5 * bodyRow.host.unit : 1 * bodyRow.host.unit
                        ringGap: 2 * bodyRow.host.unit
                        ringBlur: 18 * bodyRow.host.unit
                        ringSpread: 3 * bodyRow.host.unit
                        label: bodyRow.host.view?.browseToggleAllLabel ?? ""
                        textSize: 13
                        textWeight: Font.Normal
                        onActivated: bodyRow.host.tool.eclipseActCode(22, "")
                    }
                }
            }

            TrackedListView {
                id: browseListView
                width: parent.width
                height: parent.height - 128 * bodyRow.host.unit
                spacing: 8 * bodyRow.host.unit
                bottomMargin: 8 * bodyRow.host.unit
                reuseItems: true
                targetFocusIndex: bodyRow.host.browseCursor >= 0 && bodyRow.host.browseCursor < bodyRow.browseModel.count ? bodyRow.host.browseCursor : -1
                model: bodyRow.browseModel
                delegate: Item {
                    id: chtRow
                    required property int index
                    required property var model
                    readonly property var modelData: chtRow.model.item
                    readonly property bool rowFocused: bodyRow.host.browseZone === 6 && chtRow.index === bodyRow.host.browseCursor
                    width: browseListView.width
                    height: 60 * bodyRow.host.unit

                    Kit.FocusRing {
                        anchors.fill: parent
                        visible: chtRow.rowFocused
                        radius: 12 * bodyRow.host.unit
                        gap: 2 * bodyRow.host.unit
                        thickness: 2 * bodyRow.host.unit
                        glowColor: Kit.Tokens.glowColor
                        glowBlur: 20 * bodyRow.host.unit
                        glowSpread: 4 * bodyRow.host.unit
                        pixelScale: bodyRow.host.pixelScale
                    }

                    Rectangle {
                        anchors.fill: parent
                        radius: 12 * bodyRow.host.unit
                        color: chtRow.rowFocused ? bodyRow.host.raisedColor : bodyRow.host.groundColor
                        border.width: 1 * bodyRow.host.unit
                        border.color: chtRow.rowFocused ? bodyRow.host.coronaColor : bodyRow.host.hairlineColor
                    }

                    Rectangle {
                        id: checkBox
                        x: 14 * bodyRow.host.unit
                        y: (parent.height - height) / 2
                        width: 24 * bodyRow.host.unit
                        height: 24 * bodyRow.host.unit
                        radius: 6 * bodyRow.host.unit
                        color: (chtRow.modelData.checked === true) ? Kit.Tokens.accent : bodyRow.host.transparentColor
                        border.width: 1.5 * bodyRow.host.unit
                        border.color: (chtRow.modelData.checked === true) ? Kit.Tokens.accent : bodyRow.host.outlineColor
                        CardLine {
                            visible: chtRow.modelData.checked === true
                            anchors.centerIn: parent
                            unit: bodyRow.host.unit
                            boardLine: true
                            text: bodyRow.host.view?.browseCheckGlyph ?? ""
                            size: 14
                            weight: Font.Bold
                            color: Kit.Tokens.overAccent
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: bodyRow.host.tool.eclipseActCode(18, chtRow.modelData.indexKey ?? "")
                        }
                    }

                    CardLine {
                        x: 50 * bodyRow.host.unit
                        y: (parent.height - height) / 2
                        width: 340 * bodyRow.host.unit
                        unit: bodyRow.host.unit
                        boardLine: true
                        text: chtRow.modelData.name ?? ""
                        size: 16
                        weight: Font.DemiBold
                        color: bodyRow.host.inkColor
                        elide: Text.ElideRight
                    }

                    CardLine {
                        x: 400 * bodyRow.host.unit
                        y: (parent.height - height) / 2
                        width: 180 * bodyRow.host.unit
                        unit: bodyRow.host.unit
                        boardLine: true
                        text: chtRow.modelData.code ?? ""
                        family: Kit.Tokens.faceCode
                        size: 14
                        weight: Font.Bold
                        color: bodyRow.host.coronaColor
                        elide: Text.ElideRight
                    }

                    Rectangle {
                        anchors.right: parent.right
                        anchors.rightMargin: 14 * bodyRow.host.unit
                        y: (parent.height - height) / 2
                        width: statusBadgeLine.implicitWidth + 20 * bodyRow.host.unit
                        height: 30 * bodyRow.host.unit
                        radius: 15 * bodyRow.host.unit
                        color: chtRow.modelData.added ? Qt.alpha(bodyRow.host.coronaColor, 0.16) : bodyRow.host.raisedColor
                        border.width: 1 * bodyRow.host.unit
                        border.color: chtRow.modelData.added ? bodyRow.host.coronaColor : bodyRow.host.outlineColor
                        CardLine {
                            id: statusBadgeLine
                            anchors.centerIn: parent
                            unit: bodyRow.host.unit
                            boardLine: true
                            text: chtRow.modelData.statusWords ?? ""
                            size: 13
                            weight: Font.DemiBold
                            color: chtRow.modelData.added ? bodyRow.host.coronaColor : bodyRow.host.inkColor
                        }
                    }

                    MouseArea {
                        x: 48 * bodyRow.host.unit
                        y: 0
                        width: parent.width - 48 * bodyRow.host.unit
                        height: parent.height
                        cursorShape: Qt.PointingHandCursor
                        onClicked: bodyRow.host.tool.eclipseActCode(0, chtRow.modelData.indexKey ?? "")
                    }
                }
            }

            Item {
                width: parent.width
                height: 52 * bodyRow.host.unit
                CardLine {
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - importBtnRow.width - 16 * bodyRow.host.unit
                    unit: bodyRow.host.unit
                    boardLine: true
                    text: bodyRow.host.view?.browseImportNote ?? ""
                    size: 14
                    color: (bodyRow.host.view?.browseImportError === true) ? Kit.Tokens.error : Kit.Tokens.success
                    elide: Text.ElideRight
                }
                Row {
                    id: importBtnRow
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 10 * bodyRow.host.unit

                    CheatsEclipsePillButton {
                        id: importSelBtn
                        objectName: "browseImportSelectedBtn"
                        host: bodyRow.host
                        pillHeight: 44 * bodyRow.host.unit
                        focused: bodyRow.host.browseZone === 7
                        borderWidth: importSelBtn.focused ? 2 * bodyRow.host.unit : 1.5 * bodyRow.host.unit
                        ringGap: 2 * bodyRow.host.unit
                        ringBlur: 20 * bodyRow.host.unit
                        ringSpread: 3 * bodyRow.host.unit
                        label: bodyRow.host.view?.browseImportSelectedLabel ?? ""
                        textSize: 15
                        onActivated: bodyRow.host.tool.eclipseActCode(19, "")
                    }

                    CheatsEclipsePillButton {
                        id: importAllBtn
                        objectName: "browseImportAllBtn"
                        host: bodyRow.host
                        pillHeight: 44 * bodyRow.host.unit
                        focused: bodyRow.host.browseZone === 8
                        fillColor: Kit.Tokens.accent
                        borderWidth: importAllBtn.focused ? 2 * bodyRow.host.unit : 0
                        borderColor: bodyRow.host.coronaColor
                        ringGap: 2 * bodyRow.host.unit
                        ringBlur: 20 * bodyRow.host.unit
                        ringSpread: 3 * bodyRow.host.unit
                        label: bodyRow.host.view?.browseImportAllLabel ?? ""
                        textSize: 15
                        textColor: Kit.Tokens.overAccent
                        onActivated: bodyRow.host.tool.eclipseActCode(20, "")
                    }
                }
            }
        }
    }
}
