use cxx_qt_build::{CxxQtBuilder, QmlFile, QmlModule};

// EmuSen.App 1.0: the program's window and its screens (EmuSen_Qt.md §7, stage 1).
fn main() {
    CxxQtBuilder::new_qml_module(
        QmlModule::new("EmuSen.App")
            .version(1, 0)
            .qml_files(
                ["qml/MainDesktopLayer.qml", "qml/MainThemeEsdeLayer.qml", "qml/MainSettingsLayer.qml", "qml/MainScreensLayer.qml", "qml/Main.qml", "qml/PauseCard.qml", "qml/RewindWindowEclipse.qml", "qml/CheatSearchButton.qml", "qml/CheatSearchLeftPane.qml", "qml/CheatSearchCenterPane.qml", "qml/CheatSearchRightTabs.qml", "qml/CheatSearchRightPane.qml", "qml/CheatSearchEclipse.qml", "qml/CoreSettingsEclipse.qml", "qml/MenuCard.qml", "qml/MenuCardReference.qml", "qml/MenuCardEclipsePauseRoot.qml", "qml/MenuCardEclipseSlotGrid.qml", "qml/MenuCardEclipseControllerOverlay.qml", "qml/MenuCardEclipseDetailPane.qml", "qml/MenuCardEclipse.qml", "qml/MenuRowEclipse.qml", "qml/EclipsePillHighlight.qml", "qml/EclipseFooter.qml", "qml/EclipseArtPlate.qml", "qml/EclipseLimbBackdrop.qml", "qml/EclipseSectionHeader.qml", "qml/EclipseKeyboard.qml", "qml/HexPad.qml", "qml/EclipseBoardHelpBar.qml", "qml/SearchEclipse.qml", "qml/CollectionsEclipseAside.qml", "qml/CollectionsEclipsePickerOverlay.qml", "qml/CollectionsEclipseTypingOverlay.qml", "qml/CollectionsEclipse.qml", "qml/ToolsEclipse.qml", "qml/DebugEclipseActionPill.qml", "qml/DebugEclipseSystemStage.qml", "qml/DebugEclipseCpuStage.qml", "qml/DebugEclipseMemoryStage.qml", "qml/DebugEclipsePpuStage.qml", "qml/DebugEclipseBusStage.qml", "qml/DebugEclipseInspector.qml", "qml/DebugEclipse.qml", "qml/QuestionDialogView.qml", "qml/QuestionEclipse.qml", "qml/QuestionHost.qml", "qml/PowerDialogEclipse.qml", "qml/NoticeEclipse.qml", "qml/CardLine.qml", "qml/CardGlyph.qml", "qml/CardChevron.qml", "qml/CardPlanet.qml", "qml/CoreSymbol.qml", "qml/CardPane.qml", "qml/CardPaneEclipse.qml", "qml/ThemeHost.qml", "qml/HomeClipStage.qml", "qml/ThemesFilterPane.qml", "qml/ThemesGridPane.qml", "qml/ThemesInspectorPane.qml", "qml/Themes.qml", "qml/ThemePreviewModal.qml", "qml/Settings.qml", "qml/SettingsScreen.qml", "qml/ControllersEclipseSideNav.qml", "qml/ControllersEclipseMappingView.qml", "qml/ControllersEclipseSubViews.qml", "qml/ControllersEclipseTesterView.qml", "qml/ControllersEclipse.qml", "qml/MemoryCardsEclipse.qml", "qml/ShadersSidebar.qml", "qml/ShadersCatalogColumn.qml", "qml/ShadersPreviewStage.qml", "qml/ShadersParamsPane.qml", "qml/ShadersEclipse.qml", "qml/Cores.qml", "qml/CoresEclipseActionPill.qml", "qml/CoresEclipseLibretroMark.qml", "qml/CoresEclipseLeftPane.qml", "qml/CoresEclipseCoreListPane.qml", "qml/CoresEclipseInspectorPane.qml", "qml/CoresEclipse.qml", "qml/ToolTableEclipseRows.qml", "qml/ToolTableEclipseAside.qml", "qml/ToolTableEclipse.qml", "qml/ScraperEclipseMonitorCard.qml", "qml/ScraperEclipseListPane.qml", "qml/ScraperEclipseAside.qml", "qml/ScraperEclipse.qml", "qml/ScrapeStatusEclipse.qml", "qml/LibraryManagerEclipse.qml", "qml/PackagesEclipseLeftRail.qml", "qml/PackagesEclipseListColumn.qml", "qml/PackagesEclipseInspector.qml", "qml/PackagesEclipse.qml", "qml/PackageLayersEclipseStack.qml", "qml/PackageLayersEclipseDetail.qml", "qml/PackageLayersEclipse.qml", "qml/PackagePageEclipse.qml", "qml/CheatsEclipsePillButton.qml", "qml/CheatsEclipseSystemRail.qml", "qml/CheatsEclipseListPane.qml", "qml/CheatsEclipseDbCard.qml", "qml/CheatsEclipseRightPane.qml", "qml/CheatsEclipseBrowseBody.qml", "qml/CheatsEclipseBrowseModal.qml", "qml/CheatsEclipseEditorModal.qml", "qml/CheatsEclipse.qml", "qml/GamePage.qml", "qml/SearchScreen.qml", "qml/ListCardScreen.qml", "qml/ThemesScreen.qml", "qml/ToolScreen.qml", "qml/PageScreen.qml", "qml/HomeCardScreen.qml", "qml/PauseScreen.qml", "qml/ResumeQuestion.qml", "qml/ResumeEclipseDock.qml", "qml/ResumeEclipseStage.qml", "qml/ResumeEclipse.qml", "qml/LaunchQuestion.qml", "qml/NoticeScreen.qml", "qml/ThemeSplash.qml", "qml/DesktopLibrarySidebar.qml", "qml/DesktopLibraryInspector.qml", "qml/DesktopLibrary.qml", "qml/DesktopTable.qml", "qml/DesktopPlaying.qml", "qml/DesktopSettings.qml", "qml/DesktopDebugButton.qml", "qml/DesktopDebugInput.qml", "qml/DesktopDebugStackPanel.qml", "qml/DesktopDebugTelemetryPanels.qml", "qml/DesktopDebugVisualPanels.qml", "qml/DesktopDebugCpuMemPanels.qml", "qml/DesktopDebugTraceBusPanels.qml", "qml/DesktopDebugUnitsCliPanels.qml", "qml/DesktopDebug.qml", "qml/DesktopShell.qml"]
                    .into_iter()
                    .map(QmlFile::from)
                    .chain([QmlFile::from("qml/ThemeInk.qml").singleton(true)]),
            )
            .depend("QtQuick")
            .depend("QtQuick.Shapes")
            .depend("QtQuick.Effects")
            .depend("QtQuick.Dialogs")
            .depend("QtMultimedia")
            .depend("EmuSen.Kit")
            .depend("EmuSen.Models")
            .depend("EmuSen.Endymion")
            .depend("EmuSen.Play")
            .depend("EmuSen.ThemeHost")
            .depend("EmuSen.Esde"),
    )
    .files(["src/theme.rs", "src/style.rs", "src/cues.rs", "src/splash_sound.rs"])
    .include_dir("cpp")
    .cpp_files(["cpp/compositor_answer.h", "cpp/compositor_answer.cpp", "cpp/sound_file.h", "cpp/sound_file.cpp"])
    .qrc("themes.qrc")
    .qt_module("Quick")
    .qt_module("QuickControls2")
    // A theme's sound read through Qt Multimedia's decoder (cpp/sound_file.cpp), the module the kit's VideoClip already links.
    .qt_module("Multimedia")
    .build()
    .export();
}
