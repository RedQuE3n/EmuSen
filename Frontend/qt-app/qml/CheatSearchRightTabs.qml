pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import EmuSen.Kit as Kit
import EmuSen.App

// Right Cheat Search workbench tab body: Save Cheat, Watchpoints/Writers/Hex, and DianaSh CLI.
Item {
    id: tabs
    required property var host
    required property var pane

    readonly property alias saveEnableBtn: csSaveEnableBtn
    readonly property alias startWatchBtn: csStartWatchBtn
    readonly property alias cliRunBtn: csCliRunBtn

    width: parent.width
    clip: true

    // Tab 0: Save Cheat (live code preview + title + notes + enable + Save button).
    Column {
        visible: tabs.host.v?.isTabSave ?? true
        anchors.fill: parent
        spacing: 8 * tabs.host.boardUnit
        Rectangle {
            id: savePreviewCard
            objectName: "csSavePreviewCard"
            width: parent.width
            height: 92 * tabs.host.boardUnit
            radius: 10 * tabs.host.boardUnit
            color: Qt.rgba(0, 0, 0, 0.34)
            border.width: 1 * tabs.host.boardUnit
            border.color: ThemeInk.hairline
            Column {
                anchors.fill: parent
                anchors.margins: 10 * tabs.host.boardUnit
                spacing: 4 * tabs.host.boardUnit
                Item {
                    width: parent.width
                    height: 20 * tabs.host.boardUnit
                    CardLine {
                        objectName: "csSavePreviewTarget"
                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        unit: tabs.host.boardUnit
                        boardLine: true
                        text: tabs.host.v?.savePreviewTarget ?? ""
                        color: Kit.Tokens.accent
                        family: Kit.Tokens.faceCode
                        size: 12
                        weight: Font.Bold
                    }
                    Rectangle {
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        height: 20 * tabs.host.boardUnit
                        width: codecWords.width + 14 * tabs.host.boardUnit
                        radius: 10 * tabs.host.boardUnit
                        color: Qt.alpha(Kit.Tokens.success, 0.18)
                        border.width: 1 * tabs.host.boardUnit
                        border.color: Qt.alpha(Kit.Tokens.success, 0.45)
                        CardLine {
                            id: codecWords
                            objectName: "csSavePreviewCodec"
                            anchors.centerIn: parent
                            unit: tabs.host.boardUnit
                            boardLine: true
                            text: tabs.host.v?.savePreviewCodec ?? ""
                            color: Kit.Tokens.success
                            family: Kit.Tokens.faceCode
                            size: 11
                            weight: Font.Bold
                        }
                    }
                }
                CardLine {
                    objectName: "csSavePreviewCode"
                    width: parent.width
                    unit: tabs.host.boardUnit
                    boardLine: true
                    text: tabs.host.v?.savePreviewCode ?? ""
                    color: Kit.Tokens.textStrong
                    family: Kit.Tokens.faceCode
                    size: 13
                    weight: Font.Bold
                    maximumLineCount: 2
                    elide: Text.ElideRight
                }
                CardLine {
                    objectName: "csSavePreviewNote"
                    width: parent.width
                    unit: tabs.host.boardUnit
                    boardLine: true
                    text: tabs.host.v?.savePreviewNote ?? ""
                    color: Kit.Tokens.muted
                    size: 11
                    elide: Text.ElideRight
                }
            }
        }
        CardLine {
            unit: tabs.host.boardUnit
            boardLine: true
            text: tabs.host.v?.labels?.saveTitleLabel ?? ""
            color: Kit.Tokens.muted
            size: 12
            weight: Font.DemiBold
        }
        TextField {
            id: csSaveTitleInput
            objectName: "csSaveTitleInput"
            width: parent.width
            height: 36 * tabs.host.boardUnit
            topPadding: 4 * tabs.host.boardUnit
            bottomPadding: 4 * tabs.host.boardUnit
            leftPadding: 10 * tabs.host.boardUnit
            rightPadding: 10 * tabs.host.boardUnit
            verticalAlignment: TextInput.AlignVCenter
            text: tabs.host.v?.saveTitle ?? ""
            placeholderText: tabs.host.v?.labels?.saveTitlePlaceholder ?? ""
            color: Kit.Tokens.textStrong
            placeholderTextColor: Kit.Tokens.muted
            font.pixelSize: 13 * tabs.host.boardUnit
            onTextEdited: tabs.host.searchModel.setSaveTitle(text)
            Keys.onUpPressed: tabs.pane.tabSave.forceActiveFocus()
            Keys.onDownPressed: csSaveNotesInput.forceActiveFocus()
            background: Rectangle {
                radius: 8 * tabs.host.boardUnit
                color: Kit.Tokens.inputSurface
                border.width: (csSaveTitleInput.activeFocus ? 2 : 1) * tabs.host.boardUnit
                border.color: csSaveTitleInput.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
            }
        }
        CardLine {
            unit: tabs.host.boardUnit
            boardLine: true
            text: tabs.host.v?.labels?.saveNotesLabel ?? ""
            color: Kit.Tokens.muted
            size: 12
            weight: Font.DemiBold
        }
        TextField {
            id: csSaveNotesInput
            objectName: "csSaveNotesInput"
            width: parent.width
            height: 36 * tabs.host.boardUnit
            topPadding: 4 * tabs.host.boardUnit
            bottomPadding: 4 * tabs.host.boardUnit
            leftPadding: 10 * tabs.host.boardUnit
            rightPadding: 10 * tabs.host.boardUnit
            verticalAlignment: TextInput.AlignVCenter
            text: tabs.host.v?.saveNotes ?? ""
            placeholderText: tabs.host.v?.labels?.saveNotesPlaceholder ?? ""
            color: Kit.Tokens.textStrong
            placeholderTextColor: Kit.Tokens.muted
            font.pixelSize: 13 * tabs.host.boardUnit
            onTextEdited: tabs.host.searchModel.setSaveNotes(text)
            Keys.onUpPressed: csSaveTitleInput.forceActiveFocus()
            Keys.onDownPressed: csSaveEnableBtn.forceActiveFocus()
            background: Rectangle {
                radius: 8 * tabs.host.boardUnit
                color: Kit.Tokens.inputSurface
                border.width: (csSaveNotesInput.activeFocus ? 2 : 1) * tabs.host.boardUnit
                border.color: csSaveNotesInput.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
            }
        }
        Kit.Walkable {
            id: csSaveEnableBtn
            objectName: "csSaveEnableBtn"
            controller: tabs.host.frameController
            width: parent.width
            height: 38 * tabs.host.boardUnit
            onActivated: tabs.host.searchModel.toggleSaveEnable()
            KeyNavigation.up: tabs.pane.tabSave
            KeyNavigation.left: tabs.host.centerPane.freezeToggleBtn.enabled ? tabs.host.centerPane.freezeToggleBtn : (tabs.host.centerPane.hitsList.count > 0 ? tabs.host.centerPane.hitsList : tabs.host.leftPane.scanBtn)
            KeyNavigation.down: csSaveSubmitBtn
            Rectangle {
                anchors.fill: parent
                radius: 8 * tabs.host.boardUnit
                color: Kit.Tokens.inputSurface
                border.width: (csSaveEnableBtn.activeFocus ? 2 : 1) * tabs.host.boardUnit
                border.color: csSaveEnableBtn.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                CardLine {
                    unit: tabs.host.boardUnit
                    boardLine: true
                    anchors.left: parent.left
                    anchors.leftMargin: 12 * tabs.host.boardUnit
                    anchors.verticalCenter: parent.verticalCenter
                    text: tabs.host.v?.labels?.saveEnableLabel ?? ""
                    color: Kit.Tokens.textStrong
                    size: 13
                }
                CardLine {
                    unit: tabs.host.boardUnit
                    boardLine: true
                    anchors.right: parent.right
                    anchors.rightMargin: 12 * tabs.host.boardUnit
                    anchors.verticalCenter: parent.verticalCenter
                    text: (tabs.host.v?.saveEnable ?? true) ? (tabs.host.v?.labels?.yes ?? "") : (tabs.host.v?.labels?.no ?? "")
                    color: (tabs.host.v?.saveEnable ?? true) ? Kit.Tokens.success : Kit.Tokens.muted
                    size: 13
                    weight: Font.DemiBold
                }
            }
        }
        CardLine {
            objectName: "csSavedCheatsBadge"
            unit: tabs.host.boardUnit
            boardLine: true
            text: tabs.host.v?.savedCheatsBadge ?? ""
            color: Kit.Tokens.muted
            size: 12
        }
        CheatSearchButton {
            id: csSaveSubmitBtn
            objectName: "csSaveSubmitBtn"
            controller: tabs.host.frameController
            boardUnit: tabs.host.boardUnit
            width: parent.width
            height: 40 * tabs.host.boardUnit
            boxRadius: 20 * tabs.host.boardUnit
            primary: true
            text: tabs.host.v?.labels?.saveSubmitBtn ?? ""
            onActivated: tabs.host.searchModel.saveToYours()
            KeyNavigation.up: csSaveEnableBtn
            KeyNavigation.left: tabs.host.centerPane.freezeToggleBtn.enabled ? tabs.host.centerPane.freezeToggleBtn : (tabs.host.centerPane.hitsList.count > 0 ? tabs.host.centerPane.hitsList : tabs.host.leftPane.scanBtn)
        }
    }

    // Tab 1: Watchpoints, Writers & Live Hex.
    Flickable {
        id: inspectScroll
        visible: tabs.host.v?.isTabInspect ?? false
        anchors.fill: parent
        clip: true
        property bool fadeTop: !inspectScroll.atYBeginning
        property bool fadeBottom: !inspectScroll.atYEnd
        contentWidth: width
        contentHeight: inspectCol.implicitHeight
        boundsBehavior: Flickable.StopAtBounds
        Column {
            id: inspectCol
            width: inspectScroll.width
            spacing: 8 * tabs.host.boardUnit
            Row {
                width: parent.width
                spacing: 6 * tabs.host.boardUnit
                CheatSearchButton {
                    id: csStartWatchBtn
                    objectName: "csStartWatchBtn"
                    controller: tabs.host.frameController
                    boardUnit: tabs.host.boardUnit
                    width: 184 * tabs.host.boardUnit
                    height: 40 * tabs.host.boardUnit
                    active: tabs.host.v?.watchActive ?? false
                    toggleTone: true
                    text: tabs.host.v?.labels?.watchStartBtn ?? ""
                    onActivated: tabs.host.searchModel.startWatch()
                    KeyNavigation.up: tabs.pane.tabInspect
                    KeyNavigation.left: tabs.host.centerPane.freezeToggleBtn.enabled ? tabs.host.centerPane.freezeToggleBtn : (tabs.host.centerPane.hitsList.count > 0 ? tabs.host.centerPane.hitsList : tabs.host.leftPane.scanBtn)
                    KeyNavigation.right: csRefreshWatchBtn
                }
                CheatSearchButton {
                    id: csRefreshWatchBtn
                    objectName: "csRefreshWatchBtn"
                    controller: tabs.host.frameController
                    boardUnit: tabs.host.boardUnit
                    width: parent.width - 372 * tabs.host.boardUnit
                    height: 40 * tabs.host.boardUnit
                    text: tabs.host.v?.labels?.watchRefreshBtn ?? ""
                    onActivated: tabs.host.searchModel.refreshWatch()
                    KeyNavigation.up: tabs.pane.tabInspect
                    KeyNavigation.left: csStartWatchBtn
                    KeyNavigation.right: csClearWatchBtn
                }
                CheatSearchButton {
                    id: csClearWatchBtn
                    objectName: "csClearWatchBtn"
                    controller: tabs.host.frameController
                    boardUnit: tabs.host.boardUnit
                    width: 176 * tabs.host.boardUnit
                    height: 40 * tabs.host.boardUnit
                    text: tabs.host.v?.labels?.watchClearBtn ?? ""
                    onActivated: tabs.host.searchModel.clearWatch()
                    KeyNavigation.up: tabs.pane.tabInspect
                    KeyNavigation.left: csRefreshWatchBtn
                }
            }

            CardLine {
                unit: tabs.host.boardUnit
                boardLine: true
                text: tabs.host.v?.labels?.watchHitsHeader ?? ""
                color: Kit.Tokens.muted
                size: 14
                weight: Font.DemiBold
            }
            CardLine {
                visible: (tabs.host.v?.watchHits?.length ?? 0) === 0
                width: parent.width
                unit: tabs.host.boardUnit
                boardLine: true
                text: tabs.host.v?.labels?.noWatchHits ?? ""
                color: ThemeInk.body
                size: 14
                wrapMode: Text.WordWrap
            }
            Column {
                id: watchHitsList
                objectName: "csWatchHitsList"
                visible: (tabs.host.v?.watchHits?.length ?? 0) > 0
                width: parent.width
                spacing: 4 * tabs.host.boardUnit
                Repeater {
                    model: tabs.host.v?.watchHits?.length ?? 0
                    CardLine {
                        required property int index
                        unit: tabs.host.boardUnit
                        boardLine: true
                        width: watchHitsList.width
                        text: tabs.host.v?.watchHits?.[index]?.watchLine ?? ""
                        color: Kit.Tokens.accent
                        size: 14
                        weight: Font.DemiBold
                    }
                }
            }

            CardLine {
                unit: tabs.host.boardUnit
                boardLine: true
                text: tabs.host.v?.labels?.writersHeader ?? ""
                color: Kit.Tokens.muted
                size: 14
                weight: Font.DemiBold
            }
            CardLine {
                visible: !(tabs.host.v?.writersSupported ?? true) && (tabs.host.v?.writersAdvice ?? "").length > 0
                width: parent.width
                unit: tabs.host.boardUnit
                boardLine: true
                text: tabs.host.v?.writersAdvice ?? ""
                color: ThemeInk.attention
                size: 14
                wrapMode: Text.WordWrap
            }
            Column {
                id: writersList
                objectName: "csWritersList"
                visible: (tabs.host.v?.writerMatches?.length ?? 0) > 0
                width: parent.width
                spacing: 4 * tabs.host.boardUnit
                Repeater {
                    model: tabs.host.v?.writerMatches?.length ?? 0
                    CardLine {
                        required property int index
                        unit: tabs.host.boardUnit
                        boardLine: true
                        width: writersList.width
                        text: tabs.host.v?.writerMatches?.[index]?.writerLine ?? ""
                        color: Kit.Tokens.textStrong
                        size: 14
                        elide: Text.ElideRight
                    }
                }
            }

            CardLine {
                unit: tabs.host.boardUnit
                boardLine: true
                text: tabs.host.v?.labels?.memHeader ?? ""
                color: Kit.Tokens.muted
                size: 14
                weight: Font.DemiBold
            }
            Column {
                id: memList
                objectName: "csMemList"
                width: parent.width
                spacing: 4 * tabs.host.boardUnit
                Repeater {
                    model: tabs.host.v?.memRows?.length ?? 0
                    CardLine {
                        required property int index
                        unit: tabs.host.boardUnit
                        boardLine: true
                        width: memList.width
                        text: tabs.host.v?.memRows?.[index]?.hexLine ?? ""
                        color: ThemeInk.body
                        size: 14
                        wrapMode: Text.WrapAnywhere
                    }
                }
            }
        }
    }

    // Tab 2: DianaSh CLI.
    Column {
        visible: tabs.host.v?.isTabCli ?? false
        anchors.fill: parent
        spacing: 8 * tabs.host.boardUnit
        ListView {
            id: cliLogList
            objectName: "csCliLogList"
            width: parent.width
            height: parent.height - 54 * tabs.host.boardUnit
            clip: true
            spacing: 6 * tabs.host.boardUnit
            model: tabs.host.v?.cliLog?.length ?? 0
            delegate: Column {
                id: cliEntry
                required property int index
                readonly property var logData: tabs.host.v?.cliLog?.[cliEntry.index] ?? null
                width: cliLogList.width
                spacing: 2 * tabs.host.boardUnit
                CardLine {
                    unit: tabs.host.boardUnit
                    boardLine: true
                    width: parent.width
                    text: cliEntry.logData?.cmd ?? ""
                    color: Kit.Tokens.accent
                    size: 14
                    weight: Font.DemiBold
                    elide: Text.ElideRight
                }
                CardLine {
                    unit: tabs.host.boardUnit
                    boardLine: true
                    width: parent.width
                    text: cliEntry.logData?.output ?? ""
                    color: (cliEntry.logData?.ok ?? true) ? ThemeInk.body : Kit.Tokens.error
                    size: 14
                    wrapMode: Text.WordWrap
                }
            }
        }
        Row {
            width: parent.width
            spacing: 8 * tabs.host.boardUnit
            TextField {
                id: csCliInput
                objectName: "csCliInput"
                width: parent.width - 104 * tabs.host.boardUnit
                height: 46 * tabs.host.boardUnit
                topPadding: 4 * tabs.host.boardUnit
                bottomPadding: 4 * tabs.host.boardUnit
                leftPadding: 10 * tabs.host.boardUnit
                rightPadding: 10 * tabs.host.boardUnit
                verticalAlignment: TextInput.AlignVCenter
                text: tabs.host.v?.cliInput ?? ""
                placeholderText: tabs.host.v?.labels?.cliPlaceholder ?? ""
                color: Kit.Tokens.textStrong
                placeholderTextColor: Kit.Tokens.muted
                font.pixelSize: 14 * tabs.host.boardUnit
                onTextEdited: tabs.host.searchModel.setCliInput(text)
                onAccepted: tabs.host.searchModel.runCli(text)
                Keys.onUpPressed: tabs.pane.tabCli.forceActiveFocus()
                background: Rectangle {
                    radius: 8 * tabs.host.boardUnit
                    color: Kit.Tokens.inputSurface
                    border.width: (csCliInput.activeFocus ? 2 : 1) * tabs.host.boardUnit
                    border.color: csCliInput.activeFocus ? Kit.Tokens.accent : ThemeInk.hairline
                }
            }
            CheatSearchButton {
                id: csCliRunBtn
                objectName: "csCliRunBtn"
                controller: tabs.host.frameController
                boardUnit: tabs.host.boardUnit
                width: 96 * tabs.host.boardUnit
                height: 46 * tabs.host.boardUnit
                primary: true
                text: tabs.host.v?.labels?.cliRunBtn ?? ""
                textWeight: Font.DemiBold
                onActivated: tabs.host.searchModel.runCli(csCliInput.text)
                KeyNavigation.up: tabs.pane.tabCli
                KeyNavigation.left: tabs.host.centerPane.freezeToggleBtn.enabled ? tabs.host.centerPane.freezeToggleBtn : (tabs.host.centerPane.hitsList.count > 0 ? tabs.host.centerPane.hitsList : tabs.host.leftPane.scanBtn)
            }
        }
    }
}
