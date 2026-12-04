pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import EmuSen.Kit as Kit
import EmuSen.Models
import EmuSen.App

// Full-screen theme screenshot & metadata preview modal for both Catalog and Installed themes.
Item {
    id: root
    objectName: "themePreviewModal"
    required property real unit
    required property var modal
    required property var words
    required property string footerHelp
    required property int padFamily
    signal closeRequested()
    signal stepShot(int delta)
    signal selectShot(int index)
    signal primaryRequested()

    readonly property bool shown: root.modal?.open === true
    visible: root.shown
    anchors.fill: parent
    z: 40

    Rectangle {
        anchors.fill: parent
        color: ThemeInk.scrimDialog
        TapHandler { onTapped: root.closeRequested() }
    }

    Rectangle {
        id: card
        objectName: "themePreviewModalCard"
        anchors.horizontalCenter: parent.horizontalCenter
        y: 52 * root.unit
        width: Math.min(parent.width - 112 * root.unit, 1560 * root.unit)
        height: parent.height - 134 * root.unit
        radius: 26 * root.unit
        color: ThemeInk.surface
        border.width: 2 * root.unit
        border.color: ThemeInk.coronaSoft
        clip: true

        TapHandler { /* absorb clicks inside modal card */ }

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: 28 * root.unit
            spacing: 18 * root.unit

            // Modal header: title, author/licence metadata, rating badge, shot counter, close pill.
            RowLayout {
                Layout.fillWidth: true
                spacing: 14 * root.unit

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 4 * root.unit
                    CardLine {
                        objectName: "themePreviewModalTitle"
                        Layout.fillWidth: true
                        unit: root.unit
                        boardLine: true
                        text: root.modal?.name ?? ""
                        size: 28
                        weight: Font.Bold
                        color: Kit.Tokens.text
                        elide: Text.ElideRight
                    }
                    CardLine {
                        objectName: "themePreviewModalSubtitle"
                        Layout.fillWidth: true
                        unit: root.unit
                        boardLine: true
                        text: root.modal?.line ?? ""
                        size: 15
                        color: Kit.Tokens.muted
                        elide: Text.ElideRight
                    }
                }

                Rectangle {
                    Layout.preferredWidth: ratingTxt.width + 24 * root.unit
                    Layout.preferredHeight: 32 * root.unit
                    radius: 16 * root.unit
                    color: root.modal?.isVerified === true ? ThemeInk.successFill : root.modal?.isExperimental === true ? ThemeInk.errorFill : ThemeInk.attentionFill
                    border.width: 1 * root.unit
                    border.color: root.modal?.isVerified === true ? ThemeInk.success : root.modal?.isExperimental === true ? ThemeInk.error : ThemeInk.attention
                    CardLine {
                        id: ratingTxt
                        anchors.centerIn: parent
                        unit: root.unit
                        boardLine: true
                        text: root.modal?.ratingBadge ?? ""
                        size: 13
                        weight: Font.Bold
                        color: root.modal?.isVerified === true ? ThemeInk.success : root.modal?.isExperimental === true ? ThemeInk.error : ThemeInk.attention
                    }
                }

                Rectangle {
                    objectName: "themePreviewModalCounter"
                    Layout.preferredWidth: counterTxt.width + 24 * root.unit
                    Layout.preferredHeight: 32 * root.unit
                    radius: 16 * root.unit
                    color: ThemeInk.glassPill
                    border.width: 1 * root.unit
                    border.color: ThemeInk.hairline
                    CardLine {
                        id: counterTxt
                        anchors.centerIn: parent
                        unit: root.unit
                        boardLine: true
                        text: root.modal?.shotCounter ?? ""
                        size: 14
                        weight: Font.Bold
                        color: Kit.Tokens.coronaColor
                    }
                }

                Rectangle {
                    objectName: "themePreviewModalCloseBtn"
                    Layout.preferredWidth: closeTxt.width + 26 * root.unit
                    Layout.preferredHeight: 34 * root.unit
                    radius: 17 * root.unit
                    color: ThemeInk.glassPill
                    border.width: 1 * root.unit
                    border.color: ThemeInk.hairline
                    CardLine {
                        id: closeTxt
                        anchors.centerIn: parent
                        unit: root.unit
                        boardLine: true
                        text: root.words?.modalClose ?? ""
                        size: 14
                        weight: Font.DemiBold
                        color: Kit.Tokens.text
                    }
                    TapHandler { onTapped: root.closeRequested() }
                }
            }

            // Body: large screenshot stage + thumbnail strip on left, full metadata + CTA on right.
            RowLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                spacing: 24 * root.unit

                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    spacing: 12 * root.unit

                    Rectangle {
                        objectName: "themePreviewModalStage"
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        radius: 18 * root.unit
                        color: Kit.Tokens.voidFill
                        border.width: 1.5 * root.unit
                        border.color: ThemeInk.hairline
                        clip: true

                        Image {
                            id: stageImage
                            objectName: "themePreviewModalImage"
                            anchors.fill: parent
                            anchors.margins: 8 * root.unit
                            visible: (root.modal?.currentImage ?? "").length > 0
                            source: root.modal?.currentImage ?? ""
                            fillMode: Image.PreserveAspectFit
                            asynchronous: true
                            smooth: true
                        }

                        // Fallback stylized stage when screenshot is still downloading or theme has no static shot.
                        Item {
                            anchors.fill: parent
                            visible: (root.modal?.currentImage ?? "").length === 0
                            Column {
                                anchors.centerIn: parent
                                spacing: 14 * root.unit
                                Rectangle {
                                    anchors.horizontalCenter: parent.horizontalCenter
                                    width: 340 * root.unit
                                    height: 190 * root.unit
                                    radius: 16 * root.unit
                                    color: ThemeInk.surfaceRaised
                                    border.width: 1.5 * root.unit
                                    border.color: root.modal?.accent ?? Kit.Tokens.coronaColor
                                    Column {
                                        anchors.centerIn: parent
                                        spacing: 10 * root.unit
                                        CardLine {
                                            anchors.horizontalCenter: parent.horizontalCenter
                                            unit: root.unit
                                            boardLine: true
                                            text: root.modal?.name ?? ""
                                            size: 24
                                            weight: Font.Bold
                                            color: Kit.Tokens.text
                                        }
                                        CardLine {
                                            anchors.horizontalCenter: parent.horizontalCenter
                                            unit: root.unit
                                            boardLine: true
                                            text: root.modal?.currentLoading === true ? (root.words?.modalLoadingShot ?? "") : (root.modal?.variantsText ?? "")
                                            size: 14
                                            color: Kit.Tokens.muted
                                        }
                                    }
                                }
                            }
                        }

                        // Left/right pointer chevrons for screenshot cycling.
                        Rectangle {
                            objectName: "themePreviewPrevBtn"
                            visible: (root.modal?.shotCount ?? 0) > 1
                            anchors.left: parent.left
                            anchors.leftMargin: 16 * root.unit
                            anchors.verticalCenter: parent.verticalCenter
                            width: 44 * root.unit
                            height: 44 * root.unit
                            radius: 22 * root.unit
                            color: ThemeInk.glassStrong
                            border.width: 1 * root.unit
                            border.color: ThemeInk.coronaSoft
                            CardLine {
                                anchors.centerIn: parent
                                unit: root.unit
                                boardLine: true
                                text: root.modal?.prevGlyph ?? ""
                                size: 18
                                weight: Font.Bold
                                color: Kit.Tokens.text
                            }
                            TapHandler { onTapped: root.stepShot(-1) }
                        }

                        Rectangle {
                            objectName: "themePreviewNextBtn"
                            visible: (root.modal?.shotCount ?? 0) > 1
                            anchors.right: parent.right
                            anchors.rightMargin: 16 * root.unit
                            anchors.verticalCenter: parent.verticalCenter
                            width: 44 * root.unit
                            height: 44 * root.unit
                            radius: 22 * root.unit
                            color: ThemeInk.glassStrong
                            border.width: 1 * root.unit
                            border.color: ThemeInk.coronaSoft
                            CardLine {
                                anchors.centerIn: parent
                                unit: root.unit
                                boardLine: true
                                text: root.modal?.nextGlyph ?? ""
                                size: 18
                                weight: Font.Bold
                                color: Kit.Tokens.text
                            }
                            TapHandler { onTapped: root.stepShot(1) }
                        }
                    }

                    // Live caption bar.
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 40 * root.unit
                        radius: 12 * root.unit
                        color: ThemeInk.surfaceRaised
                        border.width: 1 * root.unit
                        border.color: ThemeInk.hairline
                        CardLine {
                            objectName: "themePreviewModalCaption"
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.leftMargin: 14 * root.unit
                            anchors.rightMargin: 14 * root.unit
                            unit: root.unit
                            boardLine: true
                            text: root.modal?.currentCaption ?? ""
                            size: 14
                            color: Kit.Tokens.text
                            elide: Text.ElideRight
                        }
                    }

                    // Thumbnail / dot strip.
                    Row {
                        objectName: "themePreviewThumbStrip"
                        Layout.alignment: Qt.AlignHCenter
                        spacing: 10 * root.unit
                        visible: (root.modal?.shotCount ?? 0) > 1

                        Repeater {
                            model: root.modal?.shots ?? []
                            Rectangle {
                                id: thumb
                                required property var modelData
                                readonly property bool isAct: thumb.modelData.active === true
                                objectName: "themePreviewThumb." + thumb.modelData.index
                                width: 88 * root.unit
                                height: 52 * root.unit
                                radius: 8 * root.unit
                                color: ThemeInk.surfaceRaised
                                border.width: (thumb.isAct ? 2.5 : 1) * root.unit
                                border.color: thumb.isAct ? Kit.Tokens.coronaColor : ThemeInk.hairline
                                clip: true

                                Image {
                                    anchors.fill: parent
                                    visible: (thumb.modelData.image ?? "").length > 0
                                    source: thumb.modelData.image ?? ""
                                    fillMode: Image.PreserveAspectCrop
                                    asynchronous: true
                                }

                                Rectangle {
                                    anchors.centerIn: parent
                                    visible: (thumb.modelData.image ?? "").length === 0
                                    width: 10 * root.unit
                                    height: 10 * root.unit
                                    radius: 5 * root.unit
                                    color: thumb.isAct ? Kit.Tokens.coronaColor : Kit.Tokens.muted
                                }

                                TapHandler { onTapped: root.selectShot(thumb.modelData.index ?? 0) }
                            }
                        }
                    }
                }

                // Right metadata & direct install/apply rail.
                Rectangle {
                    Layout.preferredWidth: 420 * root.unit
                    Layout.fillHeight: true
                    radius: 18 * root.unit
                    color: ThemeInk.surfaceRaised
                    border.width: 1 * root.unit
                    border.color: ThemeInk.hairline

                    ColumnLayout {
                        anchors.fill: parent
                        anchors.margins: 20 * root.unit
                        spacing: 14 * root.unit

                        CardLine {
                            unit: root.unit
                            boardLine: true
                            text: root.words?.modalSurvey ?? ""
                            size: 12
                            weight: Font.Bold
                            spacing: 1.2
                            color: Kit.Tokens.muted
                        }

                        CardLine {
                            objectName: "themePreviewModalNotes"
                            Layout.fillWidth: true
                            unit: root.unit
                            boardLine: true
                            text: root.modal?.notes ?? ""
                            size: 14
                            color: Kit.Tokens.text
                            wrapMode: Text.WordWrap
                            maximumLineCount: 5
                            elide: Text.ElideRight
                        }

                        CardLine {
                            unit: root.unit
                            boardLine: true
                            text: root.words?.modalVariants ?? ""
                            size: 12
                            weight: Font.Bold
                            spacing: 1.2
                            color: Kit.Tokens.muted
                        }

                        CardLine {
                            Layout.fillWidth: true
                            unit: root.unit
                            boardLine: true
                            text: root.modal?.variantsText ?? ""
                            size: 14
                            color: ThemeInk.body
                            wrapMode: Text.WordWrap
                            maximumLineCount: 3
                            elide: Text.ElideRight
                        }

                        CardLine {
                            unit: root.unit
                            boardLine: true
                            text: root.words?.modalSchemes ?? ""
                            size: 12
                            weight: Font.Bold
                            spacing: 1.2
                            color: Kit.Tokens.muted
                        }

                        CardLine {
                            Layout.fillWidth: true
                            unit: root.unit
                            boardLine: true
                            text: root.modal?.schemesText ?? ""
                            size: 14
                            color: ThemeInk.body
                            wrapMode: Text.WordWrap
                            maximumLineCount: 3
                            elide: Text.ElideRight
                        }

                        CardLine {
                            unit: root.unit
                            boardLine: true
                            text: root.words?.modalRatios ?? ""
                            size: 12
                            weight: Font.Bold
                            spacing: 1.2
                            color: Kit.Tokens.muted
                        }

                        CardLine {
                            Layout.fillWidth: true
                            unit: root.unit
                            boardLine: true
                            text: root.modal?.ratiosText ?? ""
                            size: 14
                            color: ThemeInk.body
                            elide: Text.ElideRight
                        }

                        Item { Layout.fillHeight: true }

                        // Live downloading / extracting progress bar.
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 8 * root.unit
                            visible: root.modal?.installing === true

                            CardLine {
                                objectName: "themePreviewInstallWords"
                                Layout.fillWidth: true
                                unit: root.unit
                                boardLine: true
                                text: root.modal?.installWords ?? ""
                                size: 13
                                weight: Font.DemiBold
                                color: Kit.Tokens.coronaColor
                                elide: Text.ElideRight
                            }

                            Rectangle {
                                Layout.fillWidth: true
                                Layout.preferredHeight: 8 * root.unit
                                radius: 4 * root.unit
                                color: ThemeInk.track
                                Rectangle {
                                    width: parent.width * Math.max(0.08, Math.min(1.0, (root.modal?.installProgress ?? 0) / 100.0))
                                    height: parent.height
                                    radius: parent.radius
                                    color: Kit.Tokens.accent
                                }
                            }
                        }

                        Rectangle {
                            objectName: "themePreviewModalPrimaryBtn"
                            Layout.fillWidth: true
                            Layout.preferredHeight: 50 * root.unit
                            radius: 25 * root.unit
                            color: Kit.Tokens.accent
                            border.width: 2.5 * root.unit
                            border.color: Kit.Tokens.coronaColor
                            CardLine {
                                anchors.centerIn: parent
                                unit: root.unit
                                boardLine: true
                                text: root.modal?.primaryLabel ?? ""
                                size: 16
                                weight: Font.Bold
                                color: Kit.Tokens.overAccent
                            }
                            TapHandler { onTapped: root.primaryRequested() }
                        }
                    }
                }
            }
        }
    }

    EclipseBoardHelpBar {
        objectName: "themePreviewModalHelpBar"
        x: 96 * root.unit
        y: root.height - 64 * root.unit
        width: root.width - 192 * root.unit
        height: 40 * root.unit
        unit: root.unit
        entriesJson: root.footerHelp
        padFamily: root.padFamily
    }
}
