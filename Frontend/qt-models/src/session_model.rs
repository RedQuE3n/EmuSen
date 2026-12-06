//! `SessionModel`, the running game (EmuSen_Qt.md §1.2, §1.8.2): open a game, run, pause, close. session.rs's frame
//! thread put on Qt; its reports come back through qt_thread().queue, the one way in.

use crate::display::{self, Display};
use crate::picture::Handoff;
use crate::pictures::{Shown, Slots};
use crate::resume;
use crate::session::Session;
use core::pin::Pin;
use cxx_qt_lib::{QRectF, QString};
use emusen_crystal_client::Runtime;
use emusen_platform_client::audio::{GameSound, SoundSettings};
use emusen_platform_client::{Lent, Platform};
use std::sync::Arc;

#[path = "session_model/lifecycle_resume.rs"]
mod lifecycle_resume;
#[path = "session_model/av_display.rs"]
mod av_display;
#[path = "session_model/in_game_ops.rs"]
mod in_game_ops;
#[cfg(test)]
#[path = "session_model/tests.rs"]
mod tests;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qbytearray.h");
        type QByteArray = cxx_qt_lib::QByteArray;
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qrectf.h");
        type QRectF = cxx_qt_lib::QRectF;
        include!("emusen-kit-qt/src/kinds.cxxqt.h");
        #[namespace = "Pad"]
        type PadButton = emusen_kit_qt::kinds::ffi::PadButton;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, platform_library, cxx_name = "platformLibrary", READ, WRITE = set_platform_library, NOTIFY)]
        #[qproperty(u64, feed, READ, WRITE = set_feed, NOTIFY)]
        #[qproperty(QString, cores)]
        #[qproperty(QString, engine)]
        #[qproperty(u64, pads)]
        /// The player's Rumble switch as Settings binds it, which a running game takes at once (EmuSen_Input.md §9.7); a game
        /// opened reads the setting itself, so the value before Settings has read it acts on nothing.
        #[qproperty(bool, rumble, READ, WRITE = set_rumble, NOTIFY)]
        /// The game's Volume, Output as stored, Sync to display and Pause in background as Settings binds them, which a
        /// running game takes at once; a game opened reads the settings itself (EmuSen_Qt.md §1.8.6).
        #[qproperty(f64, volume, READ, WRITE = set_volume, NOTIFY)]
        #[qproperty(QString, output, READ, WRITE = set_output, NOTIFY)]
        #[qproperty(bool, sync_to_display, cxx_name = "syncToDisplay", READ, WRITE = set_sync_to_display, NOTIFY)]
        #[qproperty(bool, pause_in_background, cxx_name = "pauseInBackground", READ, WRITE = set_pause_in_background, NOTIFY)]
        /// Whether another window is in front of the program's: a game running then is paused where Pause in background
        /// says so, and resumed when the program is in front again.
        #[qproperty(bool, background, READ, WRITE = set_background, NOTIFY)]
        /// Whether gameplay is the active foreground screen rather than paused under an overlay.
        #[qproperty(bool, in_front, cxx_name = "inFront", READ, WRITE = set_in_front, NOTIFY)]
        /// The open game's sound player as it holds itself: its volume, and the device it plays on, empty for the system default.
        #[qproperty(f64, sound_volume, cxx_name = "soundVolume", READ, NOTIFY)]
        #[qproperty(QString, sound_device, cxx_name = "soundDevice", READ, NOTIFY)]
        /// Frames run per second over the last second the game ran.
        #[qproperty(f64, fps, READ, NOTIFY)]
        /// That rate as the line over the game says it.
        #[qproperty(QString, fps_words, cxx_name = "fpsWords", READ, NOTIFY)]
        /// The status line's words: the game's name, Paused, or the last thing a save, load or failure said.
        #[qproperty(QString, status, READ, NOTIFY)]
        #[qproperty(QString, game, READ, WRITE = set_game, NOTIFY)]
        /// The console started with nothing in it (`openConsole`), by the name it was started by; empty for a game.
        #[qproperty(QString, console, READ, NOTIFY)]
        /// The saved state the next game named starts from, by its file, as a game's page asks (EmuSen_Qt.md §7.8);
        /// taken by that start, and given to the open game when it is the one named. Empty starts as Resume says.
        #[qproperty(QString, start_state, cxx_name = "startState")]
        /// Whether the next launch bypasses auto-resume and starts fresh (1.25).
        #[qproperty(bool, force_fresh, cxx_name = "forceFresh")]
        #[qproperty(bool, running, READ, NOTIFY)]
        #[qproperty(bool, paused, READ, NOTIFY)]
        /// Whether the open game's sound reaches a player.
        #[qproperty(bool, sounding, READ, NOTIFY)]
        #[qproperty(QString, problem, READ, NOTIFY)]
        /// Parent folder of the game that failed to open; empty when none.
        #[qproperty(QString, failed_folder, cxx_name = "failedFolder", READ, NOTIFY)]
        #[qproperty(f64, first_picture_ms, cxx_name = "firstPictureMs", READ, NOTIFY)]
        /// The picture's width over its height as shown; 0 before the first picture, where it fills its item.
        #[qproperty(f64, picture_aspect, cxx_name = "pictureAspect", READ, NOTIFY)]
        /// The part of the drawn picture the window shows, each a share of it: the crop a filter does not make itself.
        #[qproperty(QRectF, picture_crop, cxx_name = "pictureCrop", READ, NOTIFY)]
        /// What the Pause Card's words are made from, read as the game pauses (pause.rs's facts as plain data).
        #[qproperty(QString, card_facts, cxx_name = "cardFacts", READ, NOTIFY)]
        /// The state slot Save and Load act on, 1 to 8, kept while the program runs.
        #[qproperty(u32, slot, READ, NOTIFY)]
        /// The game's speed in percent of its own, the player's choice kept while the program runs; 0 unthrottled.
        #[qproperty(u32, speed, READ, NOTIFY)]
        /// What the last save, load or rewind came to, in the player's words.
        #[qproperty(QString, notice, READ, NOTIFY)]
        // The session's frame as its service reads it, asked when read: for a test to count frames run and gone back.
        #[qproperty(u64, frame, READ = frame_now)]
        // Stereo frames of the game's sound its player has taken in, asked when read: for a test to see sound reach the player.
        #[qproperty(u64, sounded, READ = sounded_now)]
        /// Whether that notice says something was not done.
        #[qproperty(bool, notice_attention, cxx_name = "noticeAttention", READ, NOTIFY)]
        /// Whether the Resume question is waiting for an answer, the game held unplayed (EmuSen_Interface.md §18.3).
        #[qproperty(bool, resume_asked, cxx_name = "resumeAsked", READ, NOTIFY)]
        /// The game the Resume question names.
        #[qproperty(QString, resume_subject, cxx_name = "resumeSubject", READ, NOTIFY)]
        /// Slot 0 save-state picture URL served by the session picture provider while the Resume question is shown.
        #[qproperty(QString, resume_picture, cxx_name = "resumePicture", READ, NOTIFY)]
        /// Formatted timestamp of slot 0 while the Resume question is shown.
        #[qproperty(QString, resume_when, cxx_name = "resumeWhen", READ, NOTIFY)]
        /// Friendly console display name while the Resume question is shown.
        #[qproperty(QString, resume_console, cxx_name = "resumeConsole", READ, NOTIFY)]
        /// Friendly core display name without a trailing Engine suffix while the Resume question is shown.
        #[qproperty(QString, resume_core, cxx_name = "resumeCore", READ, NOTIFY)]
        /// Core planet badge index (-1 for libretro, -2 when unknown) while the Resume question is shown.
        #[qproperty(i32, resume_planet, cxx_name = "resumePlanet", READ, NOTIFY)]
        /// Whether the running session's master cheat switch is on.
        #[qproperty(bool, master_cheats, cxx_name = "masterCheats", READ, NOTIFY)]
        /// Friendly active core name for the running session HUD.
        #[qproperty(QString, active_core, cxx_name = "activeCore", READ, NOTIFY)]
        /// Formatted Eclipse 2.0 top-left HUD pill text (FPS, speed, active core).
        #[qproperty(QString, hud_fps_pill, cxx_name = "hudFpsPill", READ, NOTIFY)]
        #[qproperty(QString, hud_guide_pill, cxx_name = "hudGuidePill", READ, CONSTANT)]
        #[qproperty(QString, hud_rewind_pill, cxx_name = "hudRewindPill", READ, CONSTANT)]
        #[qproperty(QString, hud_pause_pill, cxx_name = "hudPausePill", READ, CONSTANT)]
        #[qproperty(QString, resume_continue_label, cxx_name = "resumeContinueLabel", READ, CONSTANT)]
        #[qproperty(QString, resume_fresh_label, cxx_name = "resumeFreshLabel", READ, CONSTANT)]
        #[qproperty(QString, resume_pick_slot_label, cxx_name = "resumePickSlotLabel", READ, CONSTANT)]
        #[qproperty(QString, resume_pick_slot_sub, cxx_name = "resumePickSlotSub", READ, CONSTANT)]
        #[qproperty(QString, resume_cancel_label, cxx_name = "resumeCancelLabel", READ, CONSTANT)]
        #[qproperty(QString, resume_cancel_sub, cxx_name = "resumeCancelSub", READ, CONSTANT)]
        type SessionModel = super::SessionModelRust;

        #[cxx_name = "setPlatformLibrary"]
        fn set_platform_library(self: Pin<&mut SessionModel>, path: QString);

        #[cxx_name = "setFeed"]
        fn set_feed(self: Pin<&mut SessionModel>, feed: u64);

        #[cxx_name = "setRumble"]
        fn set_rumble(self: Pin<&mut SessionModel>, on: bool);

        #[cxx_name = "setVolume"]
        fn set_volume(self: Pin<&mut SessionModel>, volume: f64);

        #[cxx_name = "setOutput"]
        fn set_output(self: Pin<&mut SessionModel>, output: QString);

        #[cxx_name = "setSyncToDisplay"]
        fn set_sync_to_display(self: Pin<&mut SessionModel>, on: bool);

        #[cxx_name = "setPauseInBackground"]
        fn set_pause_in_background(self: Pin<&mut SessionModel>, on: bool);

        #[cxx_name = "setBackground"]
        fn set_background(self: Pin<&mut SessionModel>, on: bool);

        #[cxx_name = "setInFront"]
        fn set_in_front(self: Pin<&mut SessionModel>, on: bool);

        /// The game named by its path: naming one opens it, as `open` does; an empty name closes it.
        #[cxx_name = "setGame"]
        fn set_game(self: Pin<&mut SessionModel>, path: QString);

        /// Opens the game at `path` and runs it; a game already open is closed first.
        #[qinvokable]
        fn open(self: Pin<&mut SessionModel>, path: &QString);

        /// Starts a console with nothing in it, by its key (Start Console); a game already open is closed first, and no
        /// game is named.
        #[qinvokable]
        #[cxx_name = "openConsole"]
        fn open_console(self: Pin<&mut SessionModel>, console: &QString);

        #[qinvokable]
        fn pause(self: Pin<&mut SessionModel>);

        #[qinvokable]
        fn resume(self: Pin<&mut SessionModel>);

        /// Refreshes `cardFacts` for the active session without changing pause state.
        #[qinvokable]
        #[cxx_name = "refreshFacts"]
        fn refresh_facts(self: Pin<&mut SessionModel>);

        /// Paused if running, else resumed: emusen-qt-play's own window's answer to the menu chord, which has no Pause Card.
        #[qinvokable]
        #[cxx_name = "togglePause"]
        fn toggle_pause(self: Pin<&mut SessionModel>);

        #[qinvokable]
        fn close(self: Pin<&mut SessionModel>);

        /// Saves the active game's resume state before Sleep/Restart/Shut down, closing when `close_session` is true; empty on success.
        #[qinvokable]
        #[cxx_name = "saveForPower"]
        fn save_for_power(self: Pin<&mut SessionModel>, close_session: bool) -> QString;

        /// The slot Save and Load act on.
        #[qinvokable]
        #[cxx_name = "chooseSlot"]
        fn choose_slot(self: Pin<&mut SessionModel>, slot: u32);

        /// The game's speed chosen, applied to the running game at once and to each game opened after.
        #[qinvokable]
        #[cxx_name = "chooseSpeed"]
        fn choose_speed(self: Pin<&mut SessionModel>, percent: u32);

        /// The display settings of the open game's console read again (Settings saved, the game resumed): the picture is
        /// drawn through what they ask for from its next draw, and its shape and crop follow.
        #[qinvokable]
        #[cxx_name = "readPicture"]
        fn read_picture(self: Pin<&mut SessionModel>);

        /// A lever of `console`'s shader moved to `value`: set on the picture's chain at once when the game drawn is of
        /// that console and its chain declares `id`, else the picture read again from the settings saved.
        #[qinvokable]
        #[cxx_name = "setLever"]
        fn set_lever(self: Pin<&mut SessionModel>, console: &QString, id: &QString, value: f64);

        /// The picture's settings read anew: the picture is drawn again, a still one too.
        #[qsignal]
        #[cxx_name = "pictureRead"]
        fn picture_read(self: Pin<&mut SessionModel>);

        /// A game that ran has stopped: its path and how long it ran, in seconds, which the library records as play time
        /// under the player's limit (LibraryModel.played).
        #[qsignal]
        fn played(self: Pin<&mut SessionModel>, path: QString, seconds: f64);

        /// The game actually started running (after any Launch/Resume prompts resolved).
        #[qsignal]
        #[cxx_name = "startedPlaying"]
        fn started_playing(self: Pin<&mut SessionModel>, path: QString);

        /// The game or console named did not open, or stopped on a failure: `problem` says why.
        #[qsignal]
        #[cxx_name = "openFailed"]
        fn open_failed(self: Pin<&mut SessionModel>);

        /// The game saved to a slot, off the GUI thread; a resume waits for it.
        #[qinvokable]
        #[cxx_name = "saveState"]
        fn save_state(self: Pin<&mut SessionModel>, slot: u32);

        /// A slot loaded into the game, off the GUI thread; a resume waits for it.
        #[qinvokable]
        #[cxx_name = "loadState"]
        fn load_state(self: Pin<&mut SessionModel>, slot: u32);

        /// Read-only paused game RGBA snapshot as `[w_le, h_le, rgba...]`, or empty when inactive.
        #[qinvokable]
        #[cxx_name = "pausedFrameRgba"]
        fn paused_frame_rgba_bytes(&self) -> QByteArray;

        /// The picture on show written to the screenshots folder, off the GUI thread.
        #[qinvokable]
        fn screenshot(self: Pin<&mut SessionModel>);

        /// The game started again from the beginning, off the GUI thread; a resume waits for it.
        #[qinvokable]
        fn restart(self: Pin<&mut SessionModel>);

        /// The game returned to the reel's moment at `frame`, off the GUI thread; a resume waits for it.
        #[qinvokable]
        #[cxx_name = "rewindTo"]
        fn rewind_to(self: Pin<&mut SessionModel>, frame: u64);

        /// The Resume question answered, by the index the question gives: Continue, Start again, or -1 for B.
        #[qinvokable]
        #[cxx_name = "answerResume"]
        fn answer_resume(self: Pin<&mut SessionModel>, index: i32);

        /// The game's own disc of that index put in, off the GUI thread; a resume waits for it.
        #[qinvokable]
        #[cxx_name = "changeDisc"]
        fn change_disc(self: Pin<&mut SessionModel>, index: u32);

        /// A disc image by its file put in, off the GUI thread.
        #[qinvokable]
        #[cxx_name = "insertDisc"]
        fn insert_disc(self: Pin<&mut SessionModel>, path: &QString);

        /// The tray opened with no disc in, off the GUI thread.
        #[qinvokable]
        #[cxx_name = "ejectDisc"]
        fn eject_disc(self: Pin<&mut SessionModel>);

        /// Players 1 and 2 swap pads, said as a notice.
        #[qinvokable]
        #[cxx_name = "swapPlayers"]
        fn swap_players(self: Pin<&mut SessionModel>);

        /// A setting of the running console stored, for its games from the next start; the card's facts read again.
        #[qinvokable]
        #[cxx_name = "setConsoleSetting"]
        fn set_console_setting(self: Pin<&mut SessionModel>, key: &QString, value: &QString);

        /// Applies a core setting to the live session in console or game scope and refreshes pause facts.
        #[qinvokable]
        #[cxx_name = "changeSetting"]
        fn change_setting(self: Pin<&mut SessionModel>, scope_game: bool, key: &QString, value: &QString) -> bool;

        /// The game's cheat at `index` of its list switched in the running game at once and saved to the list; the
        /// card's facts read again.
        #[qinvokable]
        #[cxx_name = "switchCheat"]
        fn switch_cheat(self: Pin<&mut SessionModel>, index: i32, on: bool);
        /// Reloads the running game's saved cheat list into the active session.
        #[qinvokable]
        #[cxx_name = "reloadCheats"]
        fn reload_cheats(self: Pin<&mut SessionModel>);
        /// Switches the running session's master cheat enable state without altering saved entries.
        #[qinvokable]
        #[cxx_name = "setMasterCheats"]
        fn set_master_cheats(self: Pin<&mut SessionModel>, on: bool);
        /// Atomically saves staged cheat switches, reloads session cheats, and updates the master switch.
        #[qinvokable]
        #[cxx_name = "applyCheats"]
        fn apply_cheats(self: Pin<&mut SessionModel>, enabled_json: &QString, master: bool);

        /// Guide held with `button` over the running game (`PadRouter.guideChord`): pause.rs's `guide_chord` says what it asks.
        #[qinvokable]
        #[cxx_name = "guideChord"]
        fn guide_chord(self: Pin<&mut SessionModel>, button: PadButton);

        /// A key pressed or let go over the running game, by Qt's number and modifiers: a control of the console's for
        /// the game, or a hotkey's action (EmuSen_Qt.md §7.7.H6); whether the key was the game's or a hotkey's.
        #[qinvokable]
        fn key(self: Pin<&mut SessionModel>, key: i32, modifiers: i32, pressed: bool, repeated: bool) -> bool;

        /// A key no screen took away from the game (over the library, Settings or a card), by Qt's number: a hotkey's
        /// action as Mistress ran it there (EmuSen_Qt.md §7.7.H8); `library` false over the Pause Card, the game under
        /// it. Whether the key was a hotkey's.
        #[qinvokable]
        #[cxx_name = "awayKey"]
        fn away_key(self: Pin<&mut SessionModel>, key: i32, modifiers: i32, pressed: bool, repeated: bool, library: bool) -> bool;

        #[rust_name = "frame_now"]
        fn frameNow(self: &SessionModel) -> u64;

        #[rust_name = "sounded_now"]
        fn soundedNow(self: &SessionModel) -> u64;

        /// The Exit to Library hotkey over the library with a game suspended: back to the game, as Mistress's
        /// `ToggleLibrary` returns to it.
        #[qsignal]
        #[cxx_name = "gameAsked"]
        fn game_asked(self: Pin<&mut SessionModel>);

        /// The Exit to Library hotkey, whose action is the window's.
        #[qsignal]
        #[cxx_name = "exitAsked"]
        fn exit_asked(self: Pin<&mut SessionModel>);

        /// The Fullscreen hotkey, whose action is the window's.
        #[qsignal]
        #[cxx_name = "fullScreenAsked"]
        fn full_screen_asked(self: Pin<&mut SessionModel>);

        /// Opens the in-game Rewind preview window over paused gameplay.
        #[qinvokable]
        #[cxx_name = "requestRewindWindow"]
        fn request_rewind_window(self: Pin<&mut SessionModel>);

        /// The ToggleBigPicture hotkey, whose face switch is the window's.
        #[qsignal]
        #[cxx_name = "bigScreenAsked"]
        fn big_screen_asked(self: Pin<&mut SessionModel>);

        /// Emitted when gameplay requests opening the dedicated Rewind Window.
        #[qsignal]
        #[cxx_name = "rewindWindowAsked"]
        fn rewind_window_asked(self: Pin<&mut SessionModel>);

        /// Emitted when the Resume dialog requests picking a saved state slot (1-8).
        #[qsignal]
        #[cxx_name = "pickSlotAsked"]
        fn pick_slot_asked(self: Pin<&mut SessionModel>);

        /// Emitted after a paused single-step frame or breakpoint halt completes on the frame thread.
        #[qsignal]
        #[cxx_name = "debugStepped"]
        fn debug_stepped(self: Pin<&mut SessionModel>);
    }

    impl cxx_qt::Threading for SessionModel {}
}

pub struct SessionModelRust {
    pub(super) platform_library: QString,
    pub(super) feed: u64,
    pub(super) cores: QString,
    pub(super) engine: QString,
    pub(super) pads: u64,
    pub(super) rumble: bool,
    pub(super) volume: f64,
    pub(super) output: QString,
    pub(super) sync_to_display: bool,
    pub(super) pause_in_background: bool,
    pub(super) background: bool,
    pub(super) in_front: bool,
    pub(super) sound_volume: f64,
    pub(super) sound_device: QString,
    pub(super) fps: f64,
    pub(super) fps_words: QString,
    pub(super) status: QString,
    /// Whether the game was paused because the program went to the background, so it resumes as it comes back.
    pub(super) backgrounded: bool,
    /// Output's own initial value, the system default, read once from Galaxia's model.
    pub(super) output_default: Option<String>,
    pub(super) game: QString,
    pub(super) console: QString,
    pub(super) start_state: QString,
    pub(super) force_fresh: bool,
    pub(super) running: bool,
    pub(super) paused: bool,
    pub(super) sounding: bool,
    pub(super) problem: QString,
    pub(super) failed_folder: QString,
    /// What a failure of the opening is said after, Mistress's "Failed to load {name}" or "Failed to start {console}".
    pub(super) failing: String,
    /// Parent folder of the game being opened, kept for failure notice "Open its folder".
    pub(super) opening_folder: String,
    pub(super) first_picture_ms: f64,
    pub(super) picture_aspect: f64,
    pub(super) picture_crop: QRectF,
    /// The frame's shape on its console's screen and with its pixels square, as the frame thread last reported them.
    pub(super) shapes: (f64, f64),
    /// The open session's console, and what its display settings ask for.
    pub(super) display_console: Option<String>,
    /// The open game's own crop, read as it opened, in place of its console's overscan.
    pub(super) game_crop: Option<display::Crop>,
    pub(super) display: Display,
    /// Serenity's catalogue, read once.
    pub(super) catalogue: Option<serde_json::Value>,
    /// The feed's hand-off, to ask for the picture's preset.
    pub(super) handoff: Option<Handoff>,
    pub(super) card_facts: QString,
    pub(super) slot: u32,
    pub(super) speed: u32,
    pub(super) notice: QString,
    pub(super) notice_attention: bool,
    pub(super) resume_asked: bool,
    pub(super) resume_subject: QString,
    pub(super) resume_picture: QString,
    pub(super) resume_when: QString,
    pub(super) resume_console: QString,
    pub(super) resume_core: QString,
    pub(super) resume_planet: i32,
    /// The setting Resume while the opened game is held for it, until the runtime says whether it was left off.
    pub(super) holding: Option<resume::Setting>,
    /// The state the opened game is held to start from, until the runtime has opened it.
    pub(super) from_state: Option<String>,
    /// The session the card's pictures are read from, shared with the picture provider.
    pub(super) shown: Shown,
    /// State slot picture paths indexed by slot number, shared with the picture provider.
    pub(super) slot_pictures: Slots,
    /// Read again at each pause, so a picture's address names the pause it was read in.
    pub(super) serial: u64,
    /// Whether the picture provider is served in this model's engine.
    pub(super) served: bool,
    /// Saves, loads and rewinds under way off the GUI thread, and a resume asked while they run.
    pub(super) jobs: u32,
    pub(super) resume_waiting: bool,
    /// The open session's number, once the frame thread has opened it.
    pub(super) opened: Option<u32>,
    pub(super) runtime: Option<Runtime>,
    pub(super) platform: Option<Arc<Platform>>,
    pub(super) session: Option<Session>,
    /// The game's own cheat list as given to the open session.
    pub(super) cheats: Option<crate::cheats::Given>,
    pub(super) master_cheats: bool,
    pub(super) active_core: QString,
    pub(super) hud_fps_pill: QString,
    pub(super) hud_guide_pill: QString,
    pub(super) hud_rewind_pill: QString,
    pub(super) hud_pause_pill: QString,
    pub(super) resume_continue_label: QString,
    pub(super) resume_fresh_label: QString,
    pub(super) resume_pick_slot_label: QString,
    pub(super) resume_pick_slot_sub: QString,
    pub(super) resume_cancel_label: QString,
    pub(super) resume_cancel_sub: QString,
    /// The runtime holding the game after a Frame Advance, until a resume lets it run (Mistress's `AdvanceOneFrame`).
    pub(super) stepped: bool,
    /// The game running and when it began to, for the play time recorded when it stops.
    pub(super) playing: Option<(QString, std::time::Instant)>,
}

impl Default for SessionModelRust {
    fn default() -> Self {
        SessionModelRust {
            platform_library: QString::default(),
            feed: 0,
            cores: QString::default(),
            engine: QString::default(),
            pads: 0,
            rumble: false,
            volume: 1.0,
            output: QString::default(),
            sync_to_display: true,
            pause_in_background: true,
            background: false,
            in_front: true,
            sound_volume: 0.0,
            sound_device: QString::default(),
            fps: 0.0,
            fps_words: QString::default(),
            status: QString::default(),
            backgrounded: false,
            output_default: None,
            game: QString::default(),
            console: QString::default(),
            start_state: QString::default(),
            force_fresh: false,
            running: false,
            paused: false,
            sounding: false,
            problem: QString::default(),
            failed_folder: QString::default(),
            failing: String::new(),
            opening_folder: String::new(),
            first_picture_ms: 0.0,
            picture_aspect: 0.0,
            picture_crop: QRectF::new(0.0, 0.0, 1.0, 1.0),
            shapes: (0.0, 0.0),
            display_console: None,
            game_crop: None,
            display: Display::default(),
            catalogue: None,
            handoff: None,
            card_facts: QString::default(),
            slot: 1,
            speed: 100,
            notice: QString::default(),
            notice_attention: false,
            resume_asked: false,
            resume_subject: QString::default(),
            resume_picture: QString::default(),
            resume_when: QString::default(),
            resume_console: QString::default(),
            resume_core: QString::default(),
            resume_planet: -2,
            holding: None,
            from_state: None,
            shown: Shown::default(),
            slot_pictures: Slots::default(),
            serial: 0,
            served: false,
            jobs: 0,
            resume_waiting: false,
            opened: None,
            runtime: None,
            platform: None,
            session: None,
            cheats: None,
            master_cheats: true,
            active_core: QString::default(),
            hud_fps_pill: av_display::format_hud_fps_pill("", 100, ""),
            hud_guide_pill: QString::from("Guide+Up Save \u{00b7} Guide+Down Load \u{00b7} Guide+R1 Shot \u{2715}"),
            hud_rewind_pill: QString::from("Rewind (R / Select)"),
            hud_pause_pill: QString::from("Pause Menu"),
            resume_continue_label: QString::from("Resume Where You Left Off"),
            resume_fresh_label: QString::from("Start From Beginning"),
            resume_pick_slot_label: QString::from("Pick State Slot (1\u{2013}8)"),
            resume_pick_slot_sub: QString::from("Choose slot"),
            resume_cancel_label: QString::from("Cancel"),
            resume_cancel_sub: QString::from("Back to library"),
            stepped: false,
            playing: None,
        }
    }
}

impl qobject::SessionModel {
    /// SDL game sound player configured from Galaxia's base `AudioConfig` at the active device and volume (§1.8.6).
    pub(super) fn game_sound(mut self: Pin<&mut Self>) -> Result<GameSound, String> {
        let platform = self.as_mut().platform()?;
        let words = |e: emusen_platform_client::Error| e.to_string();
        platform.lend_sdl(&Lent::open("libSDL3.so.0").map_err(words)?).map_err(words)?;
        let config = platform.model_new(emusen_platform_client::galaxia::consts::MODEL_AUDIO_CONFIG).map_err(words)?;
        let mut sound = GameSound::new(&platform, SoundSettings::of_audio_config(&config).map_err(words)?).map_err(words)?;
        sound.set_volume(self.volume as f32).map_err(words)?;
        let device = crate::session::play_on(&mut sound, self.device())?;
        self.as_mut().heard_volume(sound.volume());
        self.heard_device(device);
        Ok(sound)
    }
}
