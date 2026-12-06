//! `SettingsModel`, the Settings screen as a QAbstractListModel (EmuSen_Qt.md §7.7): settings.rs's rows of the section or page shown, with the roles the kit's settings frame reads, and the focused row's pane as properties. A read runs off the GUI thread and comes back through qt_thread().queue; a change is saved through Galaxia's model at once.

#[path = "settings_model/controllers.rs"]
mod controllers;
#[path = "settings_model/list_core.rs"]
mod list_core;
#[path = "settings_model/pack_transfer.rs"]
mod pack_transfer;
#[path = "settings_model/saves_themes_scrape.rs"]
mod saves_themes_scrape;
#[path = "settings_model/shaders.rs"]
mod shaders;
#[path = "settings_model/state.rs"]
mod state;

pub use state::SettingsModelRust;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!(<QtCore/QAbstractListModel>);
        type QAbstractListModel = crate::library_model::qobject::QAbstractListModel;
    }

    unsafe extern "C++" {
        include!("cxx-qt-lib/qbytearray.h");
        type QByteArray = cxx_qt_lib::QByteArray;
        include!("cxx-qt-lib/qhash.h");
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qmodelindex.h");
        type QModelIndex = cxx_qt_lib::QModelIndex;
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/qvector.h");
        type QVector_i32 = cxx_qt_lib::QVector<i32>;
        include!("emusen-kit-qt/src/kinds.cxxqt.h");
        #[namespace = "Pad"]
        type PadButton = emusen_kit_qt::kinds::ffi::PadButton;
    }

    extern "RustQt" {
        #[qobject]
        #[base = QAbstractListModel]
        #[qml_element]
        /// The platform library, through which the settings are read and saved.
        #[qproperty(QString, platform_library, cxx_name = "platformLibrary")]
        /// The runtime's cores folder, as the library's; empty for the installation's own.
        #[qproperty(QString, cores)]
        /// A file holding the consoles' world in place of the runtime's, as the recordings script theirs; empty for the runtime.
        #[qproperty(QString, world)]
        /// Whether Settings is shown: the settings are read each time it opens.
        #[qproperty(bool, open)]
        /// The program's facts a pane names, as LibraryModel.settingsFacts writes them.
        #[qproperty(QString, facts)]
        #[qproperty(QStringList, sections, READ, CONSTANT)]
        /// The section shown, which the strip's shoulders and clicks choose.
        #[qproperty(i32, section)]
        /// The pages open under the section, the section's name first; empty on the section.
        #[qproperty(QStringList, trail, READ, NOTIFY)]
        /// The focused row, which the frame's walk sets; the pane is its.
        #[qproperty(i32, focused)]
        /// The focused row's sentence, or the bindings page's, which has no row (EmuSen_Qt.md §7.7.H).
        #[qproperty(QString, sentence, READ, NOTIFY)]
        #[qproperty(QStringList, pane_lines, cxx_name = "paneLines", READ, NOTIFY)]
        #[qproperty(QStringList, pane_muted, cxx_name = "paneMuted", READ, NOTIFY)]
        /// The tone (Kit.Tones) of the focused row's sentence; `lineTone` gives each further line's.
        #[qproperty(i32, sentence_tone, cxx_name = "sentenceTone", READ, NOTIFY)]
        /// The pane's preview: 0 none, 1 the game's picture, 2 a meter, 3 the two variants, 4 the text sizes.
        #[qproperty(i32, preview, READ, NOTIFY)]
        #[qproperty(QString, caption, READ, NOTIFY)]
        #[qproperty(f64, meter, READ, NOTIFY)]
        /// The text sizes' lines, or the two variants' names; `sampleScale` gives each line's scale.
        #[qproperty(QStringList, samples, READ, NOTIFY)]
        /// What the settings ask of the whole program, once read: the text size (its word, which the kit's tokens scale
        /// by), the light variant, reduced motion.
        #[qproperty(bool, ready, READ, NOTIFY)]
        #[qproperty(QString, text_size, cxx_name = "textSize", READ, NOTIFY)]
        #[qproperty(bool, light, READ, NOTIFY)]
        #[qproperty(QString, appearance_tone, cxx_name = "appearanceTone", READ, NOTIFY)]
        #[qproperty(bool, reduced_motion, cxx_name = "reducedMotion", READ, NOTIFY)]
        /// And of the pads (EmuSen_Qt.md §7.7.H3): Swap A and B in menus, Controller type's family (Kit.Families; -1 for
        /// Automatic), Controller notices and Rumble; the rest the pads' hand-over is given (`gamePads`).
        #[qproperty(bool, swap_buttons, cxx_name = "swapButtons", READ, NOTIFY)]
        #[qproperty(i32, controller_family, cxx_name = "controllerFamily", READ, NOTIFY)]
        #[qproperty(bool, controller_notices, cxx_name = "controllerNotices", READ, NOTIFY)]
        #[qproperty(bool, rumble, READ, NOTIFY)]
        /// And of a running game and its window (EmuSen_Qt.md §1.8.6): the game's Volume, Output as stored, Sync to
        /// display, Pause in background, and the frame rate, messages and bar over the game.
        #[qproperty(f64, volume, READ, NOTIFY = play_changed)]
        #[qproperty(QString, output, READ, NOTIFY = play_changed)]
        #[qproperty(bool, sync_to_display, cxx_name = "syncToDisplay", READ, NOTIFY = play_changed)]
        #[qproperty(bool, pause_in_background, cxx_name = "pauseInBackground", READ, NOTIFY = play_changed)]
        #[qproperty(bool, show_fps, cxx_name = "showFps", READ, NOTIFY = play_changed)]
        #[qproperty(bool, show_status_text, cxx_name = "showStatusText", READ, NOTIFY = play_changed)]
        #[qproperty(bool, show_status_bar, cxx_name = "showStatusBar", READ, NOTIFY = play_changed)]
        /// How loud the navigation sounds play, a share of full (Sound volume), and Play time counted up to, in hours.
        #[qproperty(f64, navigation_volume, cxx_name = "navigationVolume", READ, NOTIFY)]
        #[qproperty(i32, play_hours, cxx_name = "playHours", READ, NOTIFY)]
        /// Whether Guide's chords are read, by Guide chords and `gameMode`, the program's Steam Game Mode (EmuSen_Qt.md §7.7.H6).
        #[qproperty(bool, guide_chords, cxx_name = "guideChords", READ, NOTIFY)]
        #[qproperty(bool, game_mode, cxx_name = "gameMode")]
        /// The help bar's screen (HelpModel's numbers).
        #[qproperty(i32, help, READ, NOTIFY)]
        /// The pads' hand-over (`PadReader.gamePads`), whose seats the Players page shows and changes (EmuSen_Qt.md §7.7.H).
        #[qproperty(u64, game_pads, cxx_name = "gamePads")]
        /// The bindings page: whether it is shown, its drawing file, controls, labels' words, focused and held controls,
        /// its strip and caption, and whether a press is listened for or the tester runs.
        #[qproperty(bool, bindings_shown, cxx_name = "bindingsShown", READ, NOTIFY = drawn)]
        /// Eclipse `#12` / `#75` bindings state: whether keys view, whether from Pause Card, and full JSON payload.
        #[qproperty(bool, bindings_keys, cxx_name = "bindingsKeys", READ, NOTIFY = drawn)]
        #[qproperty(bool, bindings_from_card, cxx_name = "bindingsFromCard", READ, NOTIFY = drawn)]
        #[qproperty(QString, bindings_pad, cxx_name = "bindingsPad", READ, NOTIFY = drawn)]
        #[qproperty(QVariant, pad_meta, cxx_name = "padMeta", READ, NOTIFY = drawn)]
        #[qproperty(QString, pad_svg, cxx_name = "padSvg", READ, NOTIFY = pad_scalar_changed)]
        #[qproperty(i32, pad_focus, cxx_name = "padFocus", READ, NOTIFY = pad_scalar_changed)]
        #[qproperty(i32, pad_header_focus, cxx_name = "padHeaderFocus", READ, NOTIFY = pad_scalar_changed)]
        #[qproperty(f64, pad_left_scroll_y, cxx_name = "padLeftScrollY", READ, NOTIFY = pad_scalar_changed)]
        #[qproperty(f64, pad_right_scroll_y, cxx_name = "padRightScrollY", READ, NOTIFY = pad_scalar_changed)]
        #[qproperty(QString, pad_left_rows, cxx_name = "padLeftRows", READ, NOTIFY = pad_rows_changed)]
        #[qproperty(QString, pad_right_rows, cxx_name = "padRightRows", READ, NOTIFY = pad_rows_changed)]
        #[qproperty(QString, drawing, READ, NOTIFY = drawn)]
        #[qproperty(QStringList, drawing_controls, cxx_name = "drawingControls", READ, NOTIFY = drawn)]
        #[qproperty(QStringList, drawing_texts, cxx_name = "drawingTexts", READ, NOTIFY = drawn)]
        #[qproperty(i32, drawing_focus, cxx_name = "drawingFocus", READ, NOTIFY = drawn)]
        #[qproperty(QStringList, drawing_held, cxx_name = "drawingHeld", READ, NOTIFY = drawn)]
        #[qproperty(QStringList, binding_tabs, cxx_name = "bindingTabs", READ, NOTIFY = drawn)]
        #[qproperty(QString, binding_caption, cxx_name = "bindingCaption", READ, NOTIFY = drawn)]
        #[qproperty(bool, listening, READ, NOTIFY = drawn)]
        #[qproperty(bool, listening_pad, cxx_name = "listeningPad", READ, NOTIFY = drawn)]
        #[qproperty(bool, testing, READ, NOTIFY = drawn)]
        /// The tester: how far each control is pushed (the drawing's knobs), whether the interface's B is held to leave
        /// it, and how long it is held to leave.
        #[qproperty(QVariant, drawing_pushes, cxx_name = "drawingPushes", READ, NOTIFY = drawn)]
        #[qproperty(bool, tester_back, cxx_name = "testerBack", READ, NOTIFY = drawn)]
        #[qproperty(i32, tester_hold_ms, cxx_name = "testerHoldMs", READ, NOTIFY = drawn)]
        /// The Pause Card's Game Options ▸ Controllers rows, as plain data for `PauseModel.controllers` (EmuSen_Interface.md §20.3).
        #[qproperty(QString, card_controllers, cxx_name = "cardControllers", READ, NOTIFY = drawn)]
        /// The Pause Card's Game Options ▸ Display or Sound rows, as plain data for `PauseModel.settings` (settings_card.rs).
        #[qproperty(QString, card_settings, cxx_name = "cardSettings", READ, NOTIFY = drawn)]
        /// A page's question waiting for typed words: whether one is, its title and its prompt.
        #[qproperty(bool, typing, READ, NOTIFY = asked)]
        #[qproperty(QString, typing_title, cxx_name = "typingTitle", READ, NOTIFY = asked)]
        #[qproperty(QString, typing_prompt, cxx_name = "typingPrompt", READ, NOTIFY = asked)]
        /// Whether the current typing prompt is a password field masked on screen (#62).
        #[qproperty(bool, typing_secret, cxx_name = "typingSecret", READ, NOTIFY = asked)]
        /// Built-in theme manifests for Settings -> Library -> Themes (#61).
        #[qproperty(QStringList, built_ins, cxx_name = "builtIns")]
        /// Whether an EmuSen theme draws Settings, enabling Eclipse's board-projected pages.
        #[qproperty(bool, themed_settings, cxx_name = "themedSettings")]
        /// Whether Eclipse's #20 Shaders board opens on the Display Shaders door.
        #[qproperty(bool, eclipse_shaders, cxx_name = "eclipseShaders")]
        /// Eclipse `#20` Shaders overlay state and live Serenity preview feed.
        #[qproperty(bool, shaders_shown, cxx_name = "shadersShown", READ, NOTIFY = shaders_changed)]
        #[qproperty(bool, shaders_loading, cxx_name = "shadersLoading", READ, NOTIFY = shaders_changed)]
        #[qproperty(QString, shaders_board, cxx_name = "shadersBoard", READ, NOTIFY = shaders_changed)]
        #[qproperty(QString, shaders_help, cxx_name = "shadersHelp", READ, NOTIFY = shaders_changed)]
        #[qproperty(QVariant, shaders_meta, cxx_name = "shadersMeta", READ, NOTIFY = shaders_changed)]
        #[qproperty(QString, shaders_presets_json, cxx_name = "shadersPresetsJson", READ, NOTIFY = shaders_lists_changed)]
        #[qproperty(QString, shaders_categories_json, cxx_name = "shadersCategoriesJson", READ, NOTIFY = shaders_lists_changed)]
        #[qproperty(QString, shaders_sliders_json, cxx_name = "shadersSlidersJson", READ, NOTIFY = shaders_lists_changed)]
        #[qproperty(f64, shaders_split, cxx_name = "shadersSplit", READ, NOTIFY = shaders_scalar_changed)]
        #[qproperty(bool, shaders_comparing, cxx_name = "shadersComparing", READ, NOTIFY = shaders_scalar_changed)]
        #[qproperty(i32, shaders_focus_zone, cxx_name = "shadersFocusZone", READ, NOTIFY = shaders_scalar_changed)]
        #[qproperty(i32, shaders_focused_preset, cxx_name = "shadersFocusedPreset", READ, NOTIFY = shaders_scalar_changed)]
        #[qproperty(i32, shaders_focused_slider, cxx_name = "shadersFocusedSlider", READ, NOTIFY = shaders_scalar_changed)]
        #[qproperty(bool, shaders_confirm_open, cxx_name = "shadersConfirmOpen", READ, NOTIFY = shaders_scalar_changed)]
        #[qproperty(i32, shaders_source_idx, cxx_name = "shadersSourceIdx", READ, NOTIFY = shaders_scalar_changed)]
        #[qproperty(i32, shaders_category_idx, cxx_name = "shadersCategoryIdx", READ, NOTIFY = shaders_scalar_changed)]
        #[qproperty(QString, shaders_counter, cxx_name = "shadersCounter", READ, NOTIFY = shaders_scalar_changed)]
        #[qproperty(u64, shader_preview_feed, cxx_name = "shaderPreviewFeed", READ, NOTIFY = shader_preview_changed)]
        #[qproperty(QString, shader_preview_source, cxx_name = "shaderPreviewSource", READ, NOTIFY = shader_preview_changed)]
        #[qproperty(bool, shader_preview_pending, cxx_name = "shaderPreviewPending", READ, NOTIFY = shader_preview_changed)]
        #[qproperty(QString, shaders_pack_url, cxx_name = "shadersPackUrl")]
        /// Eclipse 2.0 3-column Memory Cards & Saves workbench state.
        #[qproperty(bool, saves_shown, cxx_name = "savesShown", READ, NOTIFY = saves_changed)]
        #[qproperty(QVariant, saves_meta, cxx_name = "savesMeta", READ, NOTIFY = saves_changed)]
        /// Why a read or a save failed, in the platform's words; empty when it did not.
        #[qproperty(QString, problem, READ, NOTIFY)]
        type SettingsModel = super::SettingsModelRust;
    }

    extern "RustQt" {
        #[qinvokable]
        #[cxx_override]
        fn data(self: &SettingsModel, index: &QModelIndex, role: i32) -> QVariant;

        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "roleNames"]
        fn role_names(self: &SettingsModel) -> QHash_i32_QByteArray;

        #[qinvokable]
        #[cxx_override]
        #[cxx_name = "rowCount"]
        fn row_count(self: &SettingsModel, parent: &QModelIndex) -> i32;

        /// The settings read again.
        #[qinvokable]
        fn refresh(self: Pin<&mut SettingsModel>);

        /// The tone (Kit.Tones) of the pane's further line at `index`, the text's past the tones the pane gives.
        #[qinvokable]
        #[cxx_name = "lineTone"]
        fn line_tone(self: &SettingsModel, index: i32) -> i32;

        /// The scale of the sample at `index`, 1 past the samples.
        #[qinvokable]
        #[cxx_name = "sampleScale"]
        fn sample_scale(self: &SettingsModel, index: i32) -> f64;

        /// Formats typed text for the typing overlay, masking characters when `secret` is true.
        #[qinvokable]
        #[cxx_name = "typingDisplay"]
        fn typing_display(self: &SettingsModel, text: &QString, secret: bool) -> QString;

        /// Left (-1) or Right (+1) on a row: whether it did anything.
        #[qinvokable]
        fn step(self: Pin<&mut SettingsModel>, row: i32, by: i32) -> bool;

        /// A on a row: whether it did anything.
        #[qinvokable]
        fn choose(self: Pin<&mut SettingsModel>, row: i32) -> bool;

        /// A slider row moved to `amount`, by the pad's walk or the pointer: whether it did anything.
        #[qinvokable]
        fn slide(self: Pin<&mut SettingsModel>, row: i32, amount: f64) -> bool;

        /// A lever of the shader of `system` (a console by its stored name) moved to `value` and saved: a game of that
        /// console draws with it at once.
        #[qsignal]
        fn lever(self: Pin<&mut SettingsModel>, system: QString, id: QString, value: f64);

        /// B: the page closed (true), or `left` raised on a section (false).
        #[qinvokable]
        fn back(self: Pin<&mut SettingsModel>) -> bool;

        /// A door to another screen chosen, by its name in the description.
        #[qsignal]
        fn door(self: Pin<&mut SettingsModel>, name: QString);

        /// B on a section: Settings is left.
        #[qsignal]
        fn left(self: Pin<&mut SettingsModel>);

        /// Eclipse Core Options requested from Settings > Consoles for `(system, coreName)`.
        #[qinvokable]
        #[cxx_name = "openCoreOptions"]
        fn open_core_options(self: Pin<&mut SettingsModel>) -> bool;

        #[qsignal]
        #[cxx_name = "coreOptionsAsked"]
        fn core_options_asked(self: Pin<&mut SettingsModel>, system: QString, core_name: QString);

        /// Settings closed after a value was saved through Galaxia: what the library reads from the settings may have changed.
        #[qsignal]
        fn saved(self: Pin<&mut SettingsModel>);

        /// LB (-1) or RB (+1) on a console's page: the console before or after it; false elsewhere.
        #[qinvokable]
        fn shoulder(self: Pin<&mut SettingsModel>, by: i32) -> bool;

        /// A page closed: the row that opened it is focused again.
        #[qsignal]
        fn refocus(self: Pin<&mut SettingsModel>, row: i32);

        /// A folder row's key (`Model Key`) to choose a folder for in the system's dialog, starting at `start`.
        #[qsignal]
        #[cxx_name = "chooseFolder"]
        fn choose_folder(self: Pin<&mut SettingsModel>, key: QString, start: QString);

        /// The folder chosen for a folder row's key, saved at once.
        #[qinvokable]
        #[cxx_name = "setFolder"]
        fn set_folder(self: Pin<&mut SettingsModel>, key: &QString, path: &QString);

        /// A folder to show in the system's file manager, through the program's one action for it.
        #[qsignal]
        #[cxx_name = "openFolder"]
        fn open_folder(self: Pin<&mut SettingsModel>, path: QString);

        /// The bindings page's drawing changed.
        #[qsignal]
        fn drawn(self: Pin<&mut SettingsModel>);

        /// What a running game takes from the settings changed.
        #[qsignal]
        #[cxx_name = "playChanged"]
        fn play_changed(self: Pin<&mut SettingsModel>);

        /// Words to type for a page (a profile's name), starting with `start`; `typing`, `typingTitle` and
        /// `typingPrompt` say the question, and `typed` answers.
        #[qsignal]
        #[cxx_name = "typeWords"]
        fn type_words(self: Pin<&mut SettingsModel>, start: QString);

        /// The question's words changed.
        #[qsignal]
        fn asked(self: Pin<&mut SettingsModel>);

        /// A declared action the page did not take, for the screens (Start, Home).
        #[qsignal]
        fn passed(self: Pin<&mut SettingsModel>, key: QString);

        /// A pad's button while a key is listened for: B lets the listening go.
        #[qinvokable]
        #[cxx_name = "padPressed"]
        fn pad_pressed(self: Pin<&mut SettingsModel>, button: PadButton);

        /// A row of the card's Controllers page stepped (`by` ±1) or chosen (`by` 0).
        #[qinvokable]
        #[cxx_name = "cardAct"]
        fn card_act(self: Pin<&mut SettingsModel>, index: i32, by: i32);

        /// The consoles' section with `console`'s page open, as Choose a console's options ask; false where no engine runs it.
        #[qinvokable]
        #[cxx_name = "openConsole"]
        fn open_console(self: Pin<&mut SettingsModel>, console: &QString) -> bool;

        /// The card's Display (`page` "display", on `console`'s rows) or Sound opened.
        #[qinvokable]
        #[cxx_name = "cardOpen"]
        fn card_open(self: Pin<&mut SettingsModel>, page: &QString, console: &QString);

        /// A row of the card's Display or Sound stepped (`by` ±1) or chosen (`by` 0); true where it stored a display
        /// setting the picture is to be read again for.
        #[qinvokable]
        #[cxx_name = "cardSettingsAct"]
        fn card_settings_act(self: Pin<&mut SettingsModel>, index: i32, by: i32) -> bool;

        /// B on a page a door of the card's Display opened: the page closed.
        #[qinvokable]
        #[cxx_name = "cardBack"]
        fn card_back(self: Pin<&mut SettingsModel>);

        /// The words typed for the page that asked, or none for a question let go.
        #[qinvokable]
        fn typed(self: Pin<&mut SettingsModel>, words: &QString);

        /// The seats read again from the pads' hand-over, as the pads' reader says they changed.
        #[qinvokable]
        #[cxx_name = "seatsChanged"]
        fn seats_changed(self: Pin<&mut SettingsModel>);

        /// A direction on the bindings page (`dx`, `dy`): the nearest control that way on the drawing.
        #[qinvokable]
        #[cxx_name = "bindingMove"]
        fn binding_move(self: Pin<&mut SettingsModel>, dx: i32, dy: i32);

        /// A control of the bindings page focused by the pointer.
        #[qinvokable]
        #[cxx_name = "bindingFocus"]
        fn binding_focus(self: Pin<&mut SettingsModel>, index: i32);

        /// A on the bindings page: a press listened for.
        #[qinvokable]
        #[cxx_name = "bindingAccept"]
        fn binding_accept(self: Pin<&mut SettingsModel>);

        /// Selects a player seat (`1..=N`) on Eclipse Controller bindings.
        #[qinvokable]
        #[cxx_name = "bindingPlayer"]
        fn binding_player(self: Pin<&mut SettingsModel>, player: i32) -> bool;

        /// Cycles player seat forward (+1) or backward (-1) across 1..=N on Controller bindings.
        #[qinvokable]
        #[cxx_name = "bindingStepPlayer"]
        fn binding_step_player(self: Pin<&mut SettingsModel>, by: i32) -> bool;

        /// Switches Eclipse bindings or Keyboard keys directly to `console`.
        #[qinvokable]
        #[cxx_name = "bindingConsole"]
        fn binding_console(self: Pin<&mut SettingsModel>, console: &QString) -> bool;

        /// Switches among the five Eclipse controller sub-navigation tabs.
        #[qinvokable]
        #[cxx_name = "bindingNav"]
        fn binding_nav(self: Pin<&mut SettingsModel>, tab: i32) -> bool;

        /// Steps across the five Eclipse controller sub-navigation tabs.
        #[qinvokable]
        #[cxx_name = "bindingPageStep"]
        fn binding_page_step(self: Pin<&mut SettingsModel>, by: i32) -> bool;

        /// Returns directly to Controllers settings from the Eclipse bindings breadcrumb.
        #[qinvokable]
        #[cxx_name = "bindingSettings"]
        fn binding_settings(self: Pin<&mut SettingsModel>) -> bool;

        /// Handles a pad or navigation button press on Eclipse Controller bindings / Keyboard keys.
        #[qinvokable]
        #[cxx_name = "bindingPadButton"]
        fn binding_pad_button(self: Pin<&mut SettingsModel>, button: PadButton, repeat: bool) -> bool;

        /// Controllers 3-col workspace subview, mode, variant, profile, wizard, hotkeys, and tester controls.
        #[qinvokable]
        #[cxx_name = "bindingSetSub"]
        fn binding_set_sub(self: Pin<&mut SettingsModel>, sub: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "bindingSetMode"]
        fn binding_set_mode(self: Pin<&mut SettingsModel>, keys: bool) -> bool;
        #[qinvokable]
        #[cxx_name = "bindingSetVariant"]
        fn binding_set_variant(self: Pin<&mut SettingsModel>, variant: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "bindingSetProfile"]
        fn binding_set_profile(self: Pin<&mut SettingsModel>, name: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "bindingNewProfile"]
        fn binding_new_profile(self: Pin<&mut SettingsModel>);
        #[qinvokable]
        #[cxx_name = "bindingMakeDefaultProfile"]
        fn binding_make_default_profile(self: Pin<&mut SettingsModel>);
        #[qinvokable]
        #[cxx_name = "bindingDeleteProfile"]
        fn binding_delete_profile(self: Pin<&mut SettingsModel>);
        #[qinvokable]
        #[cxx_name = "bindingStartWizard"]
        fn binding_start_wizard(self: Pin<&mut SettingsModel>) -> bool;
        #[qinvokable]
        #[cxx_name = "bindingResetAll"]
        fn binding_reset_all(self: Pin<&mut SettingsModel>);
        #[qinvokable]
        #[cxx_name = "bindingToggleAllSeats"]
        fn binding_toggle_all_seats(self: Pin<&mut SettingsModel>) -> bool;
        #[qinvokable]
        #[cxx_name = "bindingSwapSeat"]
        fn binding_swap_seat(self: Pin<&mut SettingsModel>, seat: i32);
        #[qinvokable]
        #[cxx_name = "bindingForgetSeat"]
        fn binding_forget_seat(self: Pin<&mut SettingsModel>, seat: i32);
        #[qinvokable]
        #[cxx_name = "bindingStepKeyboardPlayer"]
        fn binding_step_keyboard_player(self: Pin<&mut SettingsModel>, by: i32);
        #[qinvokable]
        #[cxx_name = "bindingListenHotkey"]
        fn binding_listen_hotkey(self: Pin<&mut SettingsModel>, action: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "bindingCycleHotkeyChord"]
        fn binding_cycle_hotkey_chord(self: Pin<&mut SettingsModel>, action: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "bindingResetHotkeys"]
        fn binding_reset_hotkeys(self: Pin<&mut SettingsModel>);
        #[qinvokable]
        #[cxx_name = "bindingStepTesterSeat"]
        fn binding_step_tester_seat(self: Pin<&mut SettingsModel>) -> bool;
        #[qinvokable]
        #[cxx_name = "bindingTestRumble"]
        fn binding_test_rumble(self: Pin<&mut SettingsModel>, motor: &QString) -> bool;

        /// Tool 7: Memory Cards & Saves 3-column workbench actions and signals.
        #[qsignal]
        #[cxx_name = "savesChanged"]
        fn saves_changed(self: Pin<&mut SettingsModel>);
        #[qsignal]
        #[cxx_name = "testCueAsked"]
        fn test_cue_asked(self: Pin<&mut SettingsModel>, device: QString);
        #[qinvokable]
        #[cxx_name = "openSavesWorkbench"]
        fn open_saves_workbench(self: Pin<&mut SettingsModel>);
        #[qinvokable]
        #[cxx_name = "savesSetFilter"]
        fn saves_set_filter(self: Pin<&mut SettingsModel>, filter: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "savesSelectCard"]
        fn saves_select_card(self: Pin<&mut SettingsModel>, path: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "savesCycleTarget"]
        fn saves_cycle_target(self: Pin<&mut SettingsModel>) -> bool;
        #[qinvokable]
        #[cxx_name = "savesCycleMode"]
        fn saves_cycle_mode(self: Pin<&mut SettingsModel>);
        #[qinvokable]
        #[cxx_name = "savesCyclePort"]
        fn saves_cycle_port(self: Pin<&mut SettingsModel>);
        #[qinvokable]
        #[cxx_name = "savesNewCard"]
        fn saves_new_card(self: Pin<&mut SettingsModel>);
        #[qinvokable]
        #[cxx_name = "savesDuplicateCard"]
        fn saves_duplicate_card(self: Pin<&mut SettingsModel>);
        #[qinvokable]
        #[cxx_name = "savesAskFormat"]
        fn saves_ask_format(self: Pin<&mut SettingsModel>) -> bool;
        #[qinvokable]
        #[cxx_name = "savesConfirm"]
        fn saves_confirm(self: Pin<&mut SettingsModel>, yes: bool);
        #[qinvokable]
        #[cxx_name = "savesTransfer"]
        fn saves_transfer(self: Pin<&mut SettingsModel>, save_id: &QString, move_save: bool);
        #[qinvokable]
        #[cxx_name = "savesAskDelete"]
        fn saves_ask_delete(self: Pin<&mut SettingsModel>, save_id: &QString) -> bool;
        #[qinvokable]
        #[cxx_name = "savesImportPerGame"]
        fn saves_import_per_game(self: Pin<&mut SettingsModel>);
        #[qinvokable]
        #[cxx_name = "savesClose"]
        fn saves_close(self: Pin<&mut SettingsModel>) -> bool;
        #[qinvokable]
        #[cxx_name = "savesPadButton"]
        fn saves_pad_button(self: Pin<&mut SettingsModel>, button: i32, repeat: bool);

        /// Resolves active core, planet, execution face, and shader metadata for the Launch Marquee.
        #[qinvokable]
        #[cxx_name = "marqueeMetaFor"]
        fn marquee_meta_for(self: &SettingsModel, system_or_console: &QString) -> QVariant;

        /// One of the help bar's declared actions on the bindings page or Hotkeys (reset, player, clear, test); one the
        /// page does not take is `passed` on.
        #[qinvokable]
        fn act(self: Pin<&mut SettingsModel>, key: &QString);

        /// A key pressed while a press is listened for, by Qt's number and modifiers: bound, or Escape cancelling;
        /// true when it was taken.
        #[qinvokable]
        #[cxx_name = "heardKey"]
        fn heard_key(self: Pin<&mut SettingsModel>, key: i32, modifiers: i32) -> bool;

        /// A key let go while the tester runs; true when it was taken.
        #[qinvokable]
        #[cxx_name = "releasedKey"]
        fn released_key(self: Pin<&mut SettingsModel>, key: i32, modifiers: i32) -> bool;

        /// A button of the interface down or up on the pads while the tester runs, before the player's swap (`swap`):
        /// whether it is B, held to leave the tester. True for a release, which the router still hears, so that no
        /// button stays held there.
        #[qinvokable]
        #[cxx_name = "testerButton"]
        fn tester_button(self: Pin<&mut SettingsModel>, button: PadButton, down: bool, swap: bool) -> bool;

        /// Selects an inline kind pill on Settings -> Library -> Themes (#61).
        #[qinvokable]
        #[cxx_name = "chooseInlinePill"]
        fn choose_inline_pill(self: Pin<&mut SettingsModel>, index: i32) -> bool;

        /// An EmuSen theme was chosen from Settings -> Library -> Themes (#61): folder for ThemeHost, empty for reference.
        #[qsignal]
        #[cxx_name = "themeUsed"]
        fn theme_used(self: Pin<&mut SettingsModel>, folder: QString);

        /// The library's look was stored from Settings -> Library -> Themes (#61): whether an ES-DE theme draws it.
        #[qsignal]
        #[cxx_name = "themeRestyled"]
        fn theme_restyled(self: Pin<&mut SettingsModel>, esde: bool);

        #[qsignal]
        #[cxx_name = "shadersChanged"]
        fn shaders_changed(self: Pin<&mut SettingsModel>);

        #[qsignal]
        #[cxx_name = "shadersScalarChanged"]
        fn shaders_scalar_changed(self: Pin<&mut SettingsModel>);

        #[qsignal]
        #[cxx_name = "shadersListsChanged"]
        fn shaders_lists_changed(self: Pin<&mut SettingsModel>);

        #[qsignal]
        #[cxx_name = "padScalarChanged"]
        fn pad_scalar_changed(self: Pin<&mut SettingsModel>);

        #[qsignal]
        #[cxx_name = "padRowsChanged"]
        fn pad_rows_changed(self: Pin<&mut SettingsModel>);

        #[qsignal]
        #[cxx_name = "shaderPreviewChanged"]
        fn shader_preview_changed(self: Pin<&mut SettingsModel>);

        #[qsignal]
        #[cxx_name = "shaderPreviewReady"]
        fn shader_preview_ready(self: Pin<&mut SettingsModel>);

        #[qsignal]
        #[cxx_name = "shadersPreviewDebounce"]
        fn shaders_preview_debounce(self: Pin<&mut SettingsModel>);

        #[qinvokable]
        #[cxx_name = "shadersInit"]
        fn shaders_init(self: Pin<&mut SettingsModel>, host_feed: u64, paused_bytes: &QByteArray);

        #[qinvokable]
        #[cxx_name = "shadersRelease"]
        fn shaders_release(self: Pin<&mut SettingsModel>);

        #[qinvokable]
        #[cxx_name = "commitShaderPreview"]
        fn commit_shader_preview(self: Pin<&mut SettingsModel>);

        #[qinvokable]
        #[cxx_name = "shadersPadButton"]
        fn shaders_pad_button(self: Pin<&mut SettingsModel>, button: PadButton, down: bool, repeat: bool) -> bool;

        #[qinvokable]
        #[cxx_name = "shadersKeyNav"]
        fn shaders_key_nav(self: Pin<&mut SettingsModel>, code: i32) -> bool;

        #[qinvokable]
        #[cxx_name = "shadersSource"]
        fn shaders_source(self: Pin<&mut SettingsModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "shadersCategory"]
        fn shaders_category(self: Pin<&mut SettingsModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "shadersFocusPreset"]
        fn shaders_focus_preset(self: Pin<&mut SettingsModel>, index: i32, activate: bool);

        #[qinvokable]
        #[cxx_name = "shadersToggleFavourite"]
        fn shaders_toggle_favourite(self: Pin<&mut SettingsModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "shadersSearch"]
        fn shaders_search(self: Pin<&mut SettingsModel>);

        #[qinvokable]
        #[cxx_name = "shadersAskRemove"]
        fn shaders_ask_remove(self: Pin<&mut SettingsModel>);

        #[qinvokable]
        #[cxx_name = "shadersConfirmRemove"]
        fn shaders_confirm_remove(self: Pin<&mut SettingsModel>, confirm: bool);

        #[qinvokable]
        #[cxx_name = "shadersStepSlider"]
        fn shaders_step_slider(self: Pin<&mut SettingsModel>, slot: i32, by: i32);

        #[qinvokable]
        #[cxx_name = "shadersSlideSlider"]
        fn shaders_slide_slider(self: Pin<&mut SettingsModel>, slot: i32, norm: f64);

        #[qinvokable]
        #[cxx_name = "shadersSetSplit"]
        fn shaders_set_split(self: Pin<&mut SettingsModel>, norm: f64);

        #[qinvokable]
        #[cxx_name = "shadersScrubSplit"]
        fn shaders_scrub_split(self: Pin<&mut SettingsModel>, delta: f64);

        #[qinvokable]
        #[cxx_name = "shadersHoldCompare"]
        fn shaders_hold_compare(self: Pin<&mut SettingsModel>, down: bool);

        #[qinvokable]
        #[cxx_name = "shadersChooseConsole"]
        fn shaders_choose_console(self: Pin<&mut SettingsModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "shadersSearchParams"]
        fn shaders_search_params(self: Pin<&mut SettingsModel>);

        #[qinvokable]
        #[cxx_name = "shadersSetParamSearch"]
        fn shaders_set_param_search(self: Pin<&mut SettingsModel>, query: &QString);

        #[qinvokable]
        #[cxx_name = "shadersResetParams"]
        fn shaders_reset_params(self: Pin<&mut SettingsModel>);

        #[qinvokable]
        #[cxx_name = "shadersOpenFolder"]
        fn shaders_open_folder(self: Pin<&mut SettingsModel>);

        #[qinvokable]
        #[cxx_name = "shadersDownloadPack"]
        fn shaders_download_pack(self: Pin<&mut SettingsModel>);

        #[qinvokable]
        #[cxx_name = "shadersCancelPackDownload"]
        fn shaders_cancel_pack_download(self: Pin<&mut SettingsModel>);

        #[qinvokable]
        #[cxx_name = "shadersPackAction"]
        fn shaders_pack_action(self: Pin<&mut SettingsModel>);

        #[qinvokable]
        #[cxx_name = "shadersBack"]
        fn shaders_back(self: Pin<&mut SettingsModel>);
    }

    unsafe extern "RustQt" {
        #[inherit]
        fn index(self: &SettingsModel, row: i32, column: i32, parent: &QModelIndex) -> QModelIndex;

        #[inherit]
        #[cxx_name = "beginRemoveRows"]
        fn begin_remove_rows(self: Pin<&mut SettingsModel>, parent: &QModelIndex, first: i32, last: i32);

        #[inherit]
        #[cxx_name = "endRemoveRows"]
        fn end_remove_rows(self: Pin<&mut SettingsModel>);

        #[inherit]
        #[cxx_name = "beginInsertRows"]
        fn begin_insert_rows(self: Pin<&mut SettingsModel>, parent: &QModelIndex, first: i32, last: i32);

        #[inherit]
        #[cxx_name = "endInsertRows"]
        fn end_insert_rows(self: Pin<&mut SettingsModel>);

        #[inherit]
        #[qsignal]
        #[cxx_name = "dataChanged"]
        fn data_changed(self: Pin<&mut SettingsModel>, top_left: &QModelIndex, bottom_right: &QModelIndex, roles: &QVector_i32);
    }

    impl cxx_qt::Threading for SettingsModel {}
    impl cxx_qt::Initialize for SettingsModel {}
}
