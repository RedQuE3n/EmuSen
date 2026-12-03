pragma ComponentBehavior: Bound
import QtQuick
import EmuSen.Kit as Kit
import EmuSen.Models

// A tool on the tool screen with its own ToolModel: Cores from Home's place, or a tool of jobs (Library Manager, Compressed
// Discs or Packages), the Scraper or Cheats as Screens names it (EmuSen_Interface.md §15; EmuSen_Qt.md §7.7; tools/jobs.rs,
// tools/scraper.rs, tools/cheats.rs).
Cores {
    id: toolScreen
    required property Screens screens
    // The screen Screens shows it as: Screens.Cores or Screens.Tool.
    required property int shownAs
    required property bool splashShown
    property alias kind: toolModel.tool
    property alias jobs: toolModel.jobs
    property alias platformLibrary: toolModel.platformLibrary
    property alias cores: toolModel.cores
    property alias world: toolModel.world
    property alias scraperTest: toolModel.scraperTest
    property alias cheatsUrl: toolModel.cheatsUrl
    property alias cheatsGame: toolModel.cheatsGame
    property alias sessionGame: toolModel.sessionGame
    property alias masterCheats: toolModel.masterCheats
    property alias consoleCounts: toolModel.consoleCounts
    readonly property alias problem: toolModel.problem
    // Open Folder on a firmware page, and what failed, which the window answers.
    signal openFolder(string path)
    signal said(string words)
    // A run ended that changed the library (the Scraper's).
    signal libraryChanged()
    // Cheats changed on disk for a game path, or master cheats switch changed.
    signal cheatsChanged(string path)
    signal cheatsMasterToggled(bool on)
    signal coreOptionsAsked(string system, string coreName)
    visible: toolScreen.screens.shown === toolScreen.shownAs
    tool: toolModel
    inputs: visible && !toolScreen.splashShown
    onBacked: toolScreen.screens.back()
    ToolModel {
        id: toolModel
        objectName: `${toolScreen.objectName}Model`
        open: toolScreen.screens.shown === toolScreen.shownAs
        eclipse: Kit.Tokens.coronaRim > 0
        onOpenFolder: (path) => toolScreen.openFolder(path)
        onLibraryChanged: toolScreen.libraryChanged()
        onCheatsChanged: (path) => toolScreen.cheatsChanged(path)
        onCheatsMasterToggled: (on) => toolScreen.cheatsMasterToggled(on)
        onCoreOptionsAsked: (system, coreName) => toolScreen.coreOptionsAsked(system, coreName)
    }
    Connections {
        target: toolModel
        function onProblemChanged() { toolScreen.said(toolModel.problem) }
    }
}
