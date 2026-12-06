pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.App

// Left Shaders column: 14-console sidebar and local shader pack management card.
Item {
    id: sidebar
    required property var host

    component ConsoleRow: Item {
        id: rowItem
        required property var modelData
        required property bool expectTv
        readonly property bool isFocused: sidebar.host.settings.shadersFocusZone === 1 && sidebar.host.activeConsoleIdx === rowItem.modelData.index
        readonly property bool isActive: rowItem.modelData.active === true
        visible: rowItem.expectTv ? (rowItem.modelData.isTv === true) : (rowItem.modelData.isTv !== true)
        width: consoleCol.width
        height: visible ? 40 * sidebar.host.px : 0
        Rectangle {
            objectName: rowItem.visible ? (rowItem.modelData.rowName ?? "") : ""
            anchors.fill: parent
            radius: 10 * sidebar.host.px
            color: rowItem.isActive ? Kit.Tokens.accent : (rowItem.isFocused ? Kit.Tokens.surfaceRaised : "transparent")
            Kit.FocusRing {
                objectName: rowItem.visible ? (rowItem.modelData.ringName ?? "") : ""
                visible: rowItem.isFocused
                anchors.fill: parent
                radius: 10 * sidebar.host.px
                gap: 2 * sidebar.host.px
                thickness: 2 * sidebar.host.px
                glowColor: Kit.Tokens.glowColor
                glowBlur: 24 * sidebar.host.px
                glowSpread: 5 * sidebar.host.px
                pixelScale: sidebar.host.pixelScale
            }
            CardLine {
                id: conName
                objectName: rowItem.visible ? (rowItem.modelData.nameName ?? "") : ""
                x: 12 * sidebar.host.px
                y: (parent.height - conName.height) / 2
                width: 156 * sidebar.host.px
                unit: sidebar.host.px
                boardLine: true
                size: 16
                weight: rowItem.isActive ? Font.DemiBold : Font.Normal
                color: rowItem.isActive ? Kit.Tokens.overAccent : Kit.Tokens.text
                elide: Text.ElideRight
                text: rowItem.modelData.name ?? ""
            }
            Rectangle {
                visible: rowItem.modelData.overridden === true
                x: conName.x + Math.min(conName.implicitWidth, conName.width) + 6 * sidebar.host.px
                y: (parent.height - height) / 2
                width: 6 * sidebar.host.px
                height: 6 * sidebar.host.px
                radius: 3 * sidebar.host.px
                color: rowItem.isActive ? Kit.Tokens.overAccent : Kit.Tokens.coronaColor
            }
            CardLine {
                objectName: rowItem.visible ? (rowItem.modelData.shaderName ?? "") : ""
                x: parent.width - 12 * sidebar.host.px - width
                y: (parent.height - height) / 2
                width: 148 * sidebar.host.px
                unit: sidebar.host.px
                boardLine: true
                size: 13
                weight: Font.Normal
                family: Kit.Tokens.faceCode
                horizontalAlignment: Text.AlignRight
                color: rowItem.isActive ? Kit.Tokens.overAccent : Kit.Tokens.muted
                elide: Text.ElideRight
                text: rowItem.modelData.activeShader ?? ""
            }
            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: sidebar.host.settings.shadersChooseConsole(rowItem.modelData.index)
            }
        }
    }

    // 14-console sidebar (x 96, y 130, w 380).
    Rectangle {
        id: consoleSidebar
        objectName: "consoleSidebar"
        x: 96 * sidebar.host.px
        y: 130 * sidebar.host.px
        width: 380 * sidebar.host.px
        height: packCard.y - consoleSidebar.y - 16 * sidebar.host.px
        radius: 18 * sidebar.host.px
        color: Kit.Tokens.inputSurface
        border.width: 1 * sidebar.host.px
        border.color: ThemeInk.hairline
        Flickable {
            id: consoleFlick
            anchors.fill: parent
            anchors.margins: 12 * sidebar.host.px
            contentWidth: width
            contentHeight: consoleCol.height
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            Column {
                id: consoleCol
                width: consoleFlick.width
                spacing: 4 * sidebar.host.px
                CardLine {
                    objectName: "consolesHeader.tv"
                    width: consoleCol.width
                    unit: sidebar.host.px
                    boardLine: true
                    size: 13
                    weight: Font.DemiBold
                    spacing: 1.56
                    capitalization: Font.AllUppercase
                    color: Kit.Tokens.muted
                    text: sidebar.host.labels?.tvHeading ?? ""
                }
                Repeater {
                    model: sidebar.host.consoles
                    ConsoleRow { expectTv: true }
                }
                Item { width: 1; height: 6 * sidebar.host.px }
                CardLine {
                    objectName: "consolesHeader.handheld"
                    width: consoleCol.width
                    unit: sidebar.host.px
                    boardLine: true
                    size: 13
                    weight: Font.DemiBold
                    spacing: 1.56
                    capitalization: Font.AllUppercase
                    color: Kit.Tokens.muted
                    text: sidebar.host.labels?.hhHeading ?? ""
                }
                Repeater {
                    model: sidebar.host.consoles
                    ConsoleRow { expectTv: false }
                }
            }
        }
    }

    // Local shader pack card (x 96, y 866, w 380).
    Rectangle {
        id: packCard
        objectName: "packCard"
        x: 96 * sidebar.host.px
        y: 866 * sidebar.host.px
        width: 380 * sidebar.host.px
        height: packCol.height + 32 * sidebar.host.px
        radius: 18 * sidebar.host.px
        color: Kit.Tokens.inputSurface
        border.width: 1 * sidebar.host.px
        border.color: ThemeInk.hairline
        readonly property bool isBusy: (sidebar.host.pack?.downloading === true) || (sidebar.host.pack?.extracting === true)
        readonly property bool hasError: (sidebar.host.pack?.errorWords ?? "").length > 0
        Column {
            id: packCol
            x: 18 * sidebar.host.px
            y: 16 * sidebar.host.px
            width: packCard.width - 36 * sidebar.host.px
            spacing: 10 * sidebar.host.px
            CardLine {
                objectName: "packTitle"
                width: parent.width
                unit: sidebar.host.px
                boardLine: true
                size: 18
                weight: Font.DemiBold
                color: Kit.Tokens.text
                text: sidebar.host.labels?.packTitle ?? ""
            }
            CardLine {
                objectName: "packStatus"
                width: parent.width
                unit: sidebar.host.px
                boardLine: true
                boardLineHeight: 21
                size: 15
                weight: Font.Normal
                color: ThemeInk.body
                wrapMode: Text.WordWrap
                text: sidebar.host.pack?.status ?? ""
            }
            Row {
                spacing: 10 * sidebar.host.px
                Rectangle {
                    id: openFolderBtn
                    objectName: "openShadersFolderButton"
                    width: openFolderText.width + 24 * sidebar.host.px
                    height: 40 * sidebar.host.px
                    radius: 20 * sidebar.host.px
                    color: Kit.Tokens.surfaceRaised
                    border.width: 1.5 * sidebar.host.px
                    border.color: openFolderBtn.isFocused ? Kit.Tokens.accent : ThemeInk.pillBorder
                    readonly property bool isFocused: sidebar.host.settings.shadersFocusZone === 2 && sidebar.host.packBtnIdx === 0
                    Kit.FocusRing {
                        objectName: "openFolderRing"
                        visible: openFolderBtn.isFocused
                        anchors.fill: parent
                        radius: 20 * sidebar.host.px
                        gap: 3 * sidebar.host.px
                        thickness: 2 * sidebar.host.px
                        glowColor: Kit.Tokens.glowColor
                        glowBlur: 28 * sidebar.host.px
                        glowSpread: 6 * sidebar.host.px
                        pixelScale: sidebar.host.pixelScale
                    }
                    CardLine {
                        id: openFolderText
                        objectName: "openShadersFolderLabel"
                        x: 12 * sidebar.host.px
                        y: (openFolderBtn.height - openFolderText.height) / 2
                        unit: sidebar.host.px
                        boardLine: true
                        size: 15
                        weight: Font.DemiBold
                        color: Kit.Tokens.text
                        text: sidebar.host.labels?.openFolder ?? ""
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: sidebar.host.settings.shadersOpenFolder()
                    }
                }
                Rectangle {
                    id: removeBtn
                    objectName: "removePackButton"
                    visible: sidebar.host.pack?.installed === true && !packCard.isBusy
                    width: removeText.width + 24 * sidebar.host.px
                    height: 40 * sidebar.host.px
                    radius: 20 * sidebar.host.px
                    color: "transparent"
                    border.width: 1.5 * sidebar.host.px
                    border.color: removeBtn.isFocused ? Kit.Tokens.accent : ThemeInk.pillBorder
                    readonly property bool isFocused: sidebar.host.settings.shadersFocusZone === 2 && sidebar.host.packBtnIdx === 1
                    Kit.FocusRing {
                        objectName: "removePackRing"
                        visible: removeBtn.isFocused
                        anchors.fill: parent
                        radius: 20 * sidebar.host.px
                        gap: 3 * sidebar.host.px
                        thickness: 2 * sidebar.host.px
                        glowColor: Kit.Tokens.glowColor
                        glowBlur: 28 * sidebar.host.px
                        glowSpread: 6 * sidebar.host.px
                        pixelScale: sidebar.host.pixelScale
                    }
                    CardLine {
                        id: removeText
                        objectName: "removePackLabel"
                        x: 12 * sidebar.host.px
                        y: (removeBtn.height - removeText.height) / 2
                        unit: sidebar.host.px
                        boardLine: true
                        size: 15
                        weight: Font.Normal
                        color: ThemeInk.body
                        text: sidebar.host.labels?.removePack ?? ""
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: sidebar.host.settings.shadersAskRemove()
                    }
                }
            }
            Row {
                spacing: 10 * sidebar.host.px
                Rectangle {
                    id: packActionBtn
                    objectName: "packActionButton"
                    width: packActionText.width + 24 * sidebar.host.px
                    height: 36 * sidebar.host.px
                    radius: 18 * sidebar.host.px
                    color: packCard.isBusy ? ThemeInk.errorFill : Kit.Tokens.accent
                    border.width: packActionBtn.isFocused || packCard.isBusy ? 1.5 * sidebar.host.px : 0
                    border.color: packActionBtn.isFocused ? Kit.Tokens.textStrong : (packCard.isBusy ? ThemeInk.error : "transparent")
                    readonly property bool isFocused: sidebar.host.settings.shadersFocusZone === 2 && sidebar.host.packBtnIdx === 2
                    Kit.FocusRing {
                        objectName: "packActionRing"
                        visible: packActionBtn.isFocused
                        anchors.fill: parent
                        radius: 18 * sidebar.host.px
                        gap: 3 * sidebar.host.px
                        thickness: 2 * sidebar.host.px
                        glowColor: Kit.Tokens.glowColor
                        glowBlur: 28 * sidebar.host.px
                        glowSpread: 6 * sidebar.host.px
                        pixelScale: sidebar.host.pixelScale
                    }
                    CardLine {
                        id: packActionText
                        objectName: "packActionLabel"
                        x: 12 * sidebar.host.px
                        y: (packActionBtn.height - packActionText.height) / 2
                        unit: sidebar.host.px
                        boardLine: true
                        size: 15
                        weight: Font.DemiBold
                        color: packCard.isBusy ? ThemeInk.error : Kit.Tokens.overAccent
                        text: packCard.isBusy ? (sidebar.host.labels?.cancelPack ?? "") : ((sidebar.host.pack?.installed === true) ? (sidebar.host.labels?.updatePack ?? "") : (sidebar.host.labels?.downloadPack ?? ""))
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: sidebar.host.settings.shadersPackAction()
                    }
                }
            }
            Column {
                visible: packCard.isBusy
                width: parent.width
                spacing: 6 * sidebar.host.px
                Rectangle {
                    id: packProgressTrack
                    objectName: "packProgressTrack"
                    width: parent.width
                    height: 6 * sidebar.host.px
                    radius: 3 * sidebar.host.px
                    color: ThemeInk.track
                    Rectangle {
                        objectName: "packProgressFill"
                        x: 0
                        y: 0
                        width: packProgressTrack.width * Math.max(0, Math.min(1, (sidebar.host.pack?.progressPct ?? 0) / 100))
                        height: packProgressTrack.height
                        radius: 3 * sidebar.host.px
                        color: Kit.Tokens.accent
                    }
                }
                CardLine {
                    objectName: "packProgressLabel"
                    width: parent.width
                    unit: sidebar.host.px
                    boardLine: true
                    boardLineHeight: 17
                    size: 13
                    weight: Font.Normal
                    color: Kit.Tokens.muted
                    elide: Text.ElideRight
                    text: sidebar.host.pack?.progressWords ?? ""
                }
            }
            CardLine {
                objectName: "packErrorLabel"
                visible: !packCard.isBusy && packCard.hasError
                width: parent.width
                unit: sidebar.host.px
                boardLine: true
                boardLineHeight: 17
                size: 13
                weight: Font.Normal
                color: ThemeInk.error
                wrapMode: Text.WordWrap
                maximumLineCount: 2
                elide: Text.ElideRight
                text: sidebar.host.pack?.errorWords ?? ""
            }
        }
    }
}
