//! `LaunchModel`: the questions before a game opens, on Qt (launch.rs; EmuSen_Qt.md §7.7): `prepare` reads the route,
//! the cores and the firmware off the interface thread, a question is put up where one is due, and `ready` names the
//! game once every question is answered; B on the firmware question gives the game up.

use crate::help::Screen;
use crate::launch::{self, Awaiting, FirmwareAnswer};
use crate::question::{back_index, Question};
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QList, QString, QStringList};
use emusen_crystal_client::shapes::FirmwareNeed;
use emusen_crystal_client::{Api, Runtime};
use emusen_platform_client::galaxia::consts::DIR_FIRMWARE;
use emusen_platform_client::Platform;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, platform_library, cxx_name = "platformLibrary")]
        /// The runtime's cores folder, as the game's; empty for the installation's own.
        #[qproperty(QString, cores)]
        #[qproperty(bool, asking, READ, NOTIFY)]
        #[qproperty(QString, title, READ, NOTIFY)]
        #[qproperty(QStringList, sentences, READ, NOTIFY)]
        #[qproperty(QString, caption, READ, NOTIFY)]
        #[qproperty(QStringList, choices, READ, NOTIFY)]
        #[qproperty(i32, back_index, cxx_name = "backIndex", READ, NOTIFY)]
        /// The help bar's screen (HelpModel's): B answers Not Now, or goes back.
        #[qproperty(i32, help, READ, NOTIFY)]
        /// What happened, said once the game is on its way: approved, opened on another engine, or what could not be checked.
        #[qproperty(QString, notice, READ, NOTIFY)]
        /// Whether that notice says something was not done.
        #[qproperty(bool, notice_attention, cxx_name = "noticeAttention", READ, NOTIFY)]
        /// 3-second skippable Eclipse 2.0 Launch Marquee state and metadata.
        #[qproperty(bool, marquee_shown, cxx_name = "marqueeShown", READ, NOTIFY = marquee_changed)]
        #[qproperty(i32, marquee_duration_ms, cxx_name = "marqueeDurationMs")]
        #[qproperty(i32, marquee_elapsed_ms, cxx_name = "marqueeElapsedMs", READ, NOTIFY = marquee_changed)]
        #[qproperty(f64, marquee_progress, cxx_name = "marqueeProgress", READ, NOTIFY = marquee_changed)]
        #[qproperty(QString, marquee_title, cxx_name = "marqueeTitle", READ, NOTIFY = marquee_changed)]
        #[qproperty(QString, marquee_system, cxx_name = "marqueeSystem", READ, NOTIFY = marquee_changed)]
        #[qproperty(i32, marquee_planet, cxx_name = "marqueePlanet", READ, NOTIFY = marquee_changed)]
        #[qproperty(QString, marquee_core, cxx_name = "marqueeCore", READ, NOTIFY = marquee_changed)]
        #[qproperty(QString, marquee_face, cxx_name = "marqueeFace", READ, NOTIFY = marquee_changed)]
        #[qproperty(QString, marquee_shader, cxx_name = "marqueeShader", READ, NOTIFY = marquee_changed)]
        #[qproperty(QString, marquee_slot, cxx_name = "marqueeSlot", READ, NOTIFY = marquee_changed)]
        #[qproperty(QString, marquee_summary, cxx_name = "marqueeSummary", READ, NOTIFY = marquee_changed)]
        #[qproperty(QString, marquee_cover, cxx_name = "marqueeCover", READ, NOTIFY = marquee_changed)]
        #[qproperty(QString, marquee_logo, cxx_name = "marqueeLogo", READ, NOTIFY = marquee_changed)]
        #[qproperty(bool, marquee_empty_bios, cxx_name = "marqueeEmptyBios", READ, NOTIFY = marquee_changed)]
        #[qproperty(QString, marquee_skip_label, cxx_name = "marqueeSkipLabel", READ, NOTIFY = marquee_changed)]
        #[qproperty(QString, marquee_cancel_label, cxx_name = "marqueeCancelLabel", READ, NOTIFY = marquee_changed)]
        type LaunchModel = super::LaunchModelRust;
    }

    extern "RustQt" {
        /// The game by its path, asked about before it opens.
        #[qinvokable]
        fn prepare(self: Pin<&mut LaunchModel>, path: &QString);
        /// The question answered by the choice's index; -1 for B with no answer.
        #[qinvokable]
        fn answer(self: Pin<&mut LaunchModel>, index: i32);
        /// Starts the 3-second skippable Launch Marquee card before session handoff.
        #[qinvokable]
        #[cxx_name = "beginMarquee"]
        fn begin_marquee(
            self: Pin<&mut LaunchModel>,
            target: &QString,
            title: &QString,
            system: &QString,
            planet: i32,
            core: &QString,
            face: &QString,
            shader: &QString,
            slot: &QString,
            cover: &QString,
            logo: &QString,
            empty_bios: bool,
        );
        /// Advances the Launch Marquee timer by `delta_ms`, emitting `handoff` once complete.
        #[qinvokable]
        #[cxx_name = "tickMarquee"]
        fn tick_marquee(self: Pin<&mut LaunchModel>, delta_ms: i32);
        /// Immediately skips the Launch Marquee and hands off to the session.
        #[qinvokable]
        #[cxx_name = "skipMarquee"]
        fn skip_marquee(self: Pin<&mut LaunchModel>);
        /// Cancels the Launch Marquee and returns to the previous screen without starting.
        #[qinvokable]
        #[cxx_name = "cancelMarquee"]
        fn cancel_marquee(self: Pin<&mut LaunchModel>);
        /// Routes pad buttons on the Launch Marquee (`Accept` skips, `Back` cancels).
        #[qinvokable]
        #[cxx_name = "handleMarqueePad"]
        fn handle_marquee_pad(self: Pin<&mut LaunchModel>, button: i32, repeat: bool);
        /// Every question answered: the game opens.
        #[qsignal]
        fn ready(self: Pin<&mut LaunchModel>, path: QString);
        /// The game given up on a question or cancelled on the Launch Marquee: nothing opens.
        #[qsignal]
        fn dropped(self: Pin<&mut LaunchModel>, path: QString);
        /// Launch Marquee state or progress changed.
        #[qsignal]
        #[cxx_name = "marqueeChanged"]
        fn marquee_changed(self: Pin<&mut LaunchModel>);
        /// Launch Marquee completed or skipped: hand off to game or empty console BIOS session.
        #[qsignal]
        fn handoff(self: Pin<&mut LaunchModel>, target: QString, empty_bios: bool);
    }

    impl cxx_qt::Threading for LaunchModel {}
}

/// What is asked now.
enum Asked {
    Approval(Box<Awaiting>),
    Firmware(Vec<FirmwareNeed>),
}

pub struct LaunchModelRust {
    platform_library: QString,
    cores: QString,
    asking: bool,
    title: QString,
    sentences: QStringList,
    caption: QString,
    choices: QStringList,
    back_index: i32,
    help: i32,
    notice: QString,
    notice_attention: bool,
    marquee_shown: bool,
    marquee_duration_ms: i32,
    marquee_elapsed_ms: i32,
    marquee_progress: f64,
    marquee_title: QString,
    marquee_system: QString,
    marquee_planet: i32,
    marquee_core: QString,
    marquee_face: QString,
    marquee_shader: QString,
    marquee_slot: QString,
    marquee_summary: QString,
    marquee_cover: QString,
    marquee_logo: QString,
    marquee_empty_bios: bool,
    marquee_skip_label: QString,
    marquee_cancel_label: QString,
    marquee_target: String,
    runtime: Option<Runtime>,
    folder: String,
    path: String,
    asked: Option<Asked>,
    /// Counts the games prepared, so an answer that comes back after another game was chosen is dropped.
    serial: u64,
}

impl Default for LaunchModelRust {
    fn default() -> Self {
        LaunchModelRust {
            platform_library: QString::default(),
            cores: QString::default(),
            asking: false,
            title: QString::default(),
            sentences: QStringList::default(),
            caption: QString::default(),
            choices: QStringList::default(),
            back_index: -1,
            help: 0,
            notice: QString::default(),
            notice_attention: false,
            marquee_shown: false,
            marquee_duration_ms: launch::DEFAULT_MARQUEE_MS,
            marquee_elapsed_ms: 0,
            marquee_progress: 0.0,
            marquee_title: QString::default(),
            marquee_system: QString::default(),
            marquee_planet: 0,
            marquee_core: QString::default(),
            marquee_face: QString::default(),
            marquee_shader: QString::default(),
            marquee_slot: QString::default(),
            marquee_summary: QString::default(),
            marquee_cover: QString::default(),
            marquee_logo: QString::default(),
            marquee_empty_bios: false,
            marquee_skip_label: QString::from("Start Now"),
            marquee_cancel_label: QString::from("Cancel"),
            marquee_target: String::new(),
            runtime: None,
            folder: String::new(),
            path: String::new(),
            asked: None,
            serial: 0,
        }
    }
}

fn list(words: &[String]) -> QStringList {
    let items: QList<QString> = words.iter().map(|w| QString::from(w.as_str())).collect();
    QStringList::from(&items)
}

impl qobject::LaunchModel {
    /// The runtime, made once on the platform library with the game's configuration, and the firmware folder's path.
    fn runtime(mut self: Pin<&mut Self>) -> Result<Runtime, String> {
        if let Some(runtime) = &self.runtime {
            return Ok(runtime.clone());
        }
        let library = self.platform_library.to_string();
        let platform = Platform::load(&library).map_err(|e| e.to_string())?;
        let config = crate::clients::runtime_config(&platform, &self.cores.to_string())?;
        let runtime = Api::load(&library).map_err(|e| e.to_string()).and_then(|api| crate::clients::runtime(&api, &config))?.0;
        // An unset folder is said in general words, an unreadable one said too (EmuSen_Qt.md §7.9, item 5).
        let folder = match platform.directory(DIR_FIRMWARE) {
            Ok(folder) => folder.map(|d| d.display().to_string()),
            Err(e) => {
                self.as_mut().set_problem(format!("The firmware folder could not be read: {e}"));
                None
            }
        };
        let folder = folder.unwrap_or_else(|| "the firmware folder".to_owned());
        self.as_mut().rust_mut().folder = folder;
        self.as_mut().rust_mut().runtime = Some(runtime.clone());
        Ok(runtime)
    }

    pub fn prepare(mut self: Pin<&mut Self>, path: &QString) {
        let serial = self.serial + 1;
        self.as_mut().rust_mut().serial = serial;
        self.as_mut().rust_mut().path = path.to_string();
        self.as_mut().set_notice(String::new());
        self.as_mut().put_up(None);
        let runtime = match self.as_mut().runtime() {
            Ok(runtime) => runtime,
            // No runtime to ask: the game's own open says why, on the screen (§7.9).
            Err(_) => return self.go(),
        };
        let path = path.to_string();
        let queue = self.qt_thread();
        emusen_platform_client::diag::spawn_comm("emu-ui-io", "launch-prepare-worker", emusen_platform_client::diag::ThreadRole::UiWorker, move || {
            let found = launch::approval_of(&runtime, &path);
            let _ = queue.queue(move |model| model.approval_read(serial, found));
        });
    }

    fn approval_read(mut self: Pin<&mut Self>, serial: u64, found: Option<Awaiting>) {
        if serial != self.serial {
            return;
        }
        match found {
            Some(found) if found.held.is_some() => {
                let words = launch::held_notice(&found.asking.name, found.instead.as_deref().unwrap_or_default(), found.held.as_deref().unwrap_or_default());
                self.as_mut().set_notice(words);
                self.firmware();
            }
            Some(found) => {
                let question = launch::approval_question(&found);
                self.as_mut().rust_mut().help = crate::help_model::shown_screen(Screen::Question);
                self.as_mut().help_changed();
                self.put_up(Some((question, Asked::Approval(Box::new(found)))));
            }
            None => self.firmware(),
        }
    }

    /// The firmware the game's engine requires and the library lacks, read off the interface thread.
    fn firmware(self: Pin<&mut Self>) {
        let Some(runtime) = self.runtime.clone() else { return self.go() };
        let (path, serial) = (self.path.clone(), self.serial);
        let queue = self.qt_thread();
        emusen_platform_client::diag::spawn_comm("emu-ui-io", "launch-firmware-worker", emusen_platform_client::diag::ThreadRole::UiWorker, move || {
            let engine = launch::engine_of(&runtime, &path);
            // A failed check is said, never read as none needed (EmuSen_Qt.md §7.9, item 5).
            let needs = runtime.firmware_needed(&path, engine.as_deref()).map(|n| n.into_iter().filter(|n| n.required).collect()).map_err(|e| e.to_string());
            let _ = queue.queue(move |model| model.firmware_checked(serial, needs));
        });
    }

    /// A failed check is never read as "no firmware needed": the player is told, and the game's own open says the rest.
    fn firmware_checked(mut self: Pin<&mut Self>, serial: u64, needs: Result<Vec<FirmwareNeed>, String>) {
        match needs {
            Ok(needs) => self.firmware_read(serial, needs),
            Err(e) if serial == self.serial => {
                self.as_mut().set_problem(launch::firmware_unchecked(&e));
                self.go();
            }
            Err(_) => {}
        }
    }

    fn firmware_read(mut self: Pin<&mut Self>, serial: u64, needs: Vec<FirmwareNeed>) {
        if serial != self.serial {
            return;
        }
        let Some(first) = needs.first() else { return self.go() };
        let question = launch::firmware_question(first, &self.folder);
        self.as_mut().rust_mut().help = crate::help_model::shown_screen(Screen::QuestionBack);
        self.as_mut().help_changed();
        self.put_up(Some((question, Asked::Firmware(needs))));
    }

    pub fn answer(mut self: Pin<&mut Self>, index: i32) {
        let Some(asked) = self.as_mut().rust_mut().asked.take() else { return };
        self.as_mut().put_up(None);
        match asked {
            Asked::Approval(found) => {
                let yes = index == 1;
                if yes {
                    let refused = self.runtime.as_ref().and_then(|r| r.core_approve(&found.asking.sha256).err()).map(|e| e.to_string());
                    self.as_mut().set_notice(launch::approved_notice(&found, refused.as_deref()));
                } else if let Some(instead) = &found.instead {
                    self.as_mut().set_notice(launch::fallback_notice(&found.asking.name, instead));
                }
                self.firmware();
            }
            Asked::Firmware(mut needs) => match launch::firmware_answer(index) {
                FirmwareAnswer::PlayWithout => {
                    needs.remove(0);
                    let serial = self.serial;
                    self.firmware_read(serial, needs);
                }
                FirmwareAnswer::CheckAgain => self.firmware(),
                FirmwareAnswer::Back => {
                    let path = QString::from(self.path.as_str());
                    self.dropped(path);
                }
            },
        }
    }

    fn go(mut self: Pin<&mut Self>) {
        let path = QString::from(self.path.as_str());
        self.as_mut().put_up(None);
        self.ready(path);
    }

    fn set_notice(self: Pin<&mut Self>, words: String) {
        self.said(words, false);
    }

    /// A notice that says something was not done.
    fn set_problem(self: Pin<&mut Self>, words: String) {
        self.said(words, true);
    }

    fn said(mut self: Pin<&mut Self>, words: String, attention: bool) {
        let words = QString::from(words.as_str());
        if self.notice_attention != attention {
            self.as_mut().rust_mut().notice_attention = attention;
            self.as_mut().notice_attention_changed();
        }
        if self.notice != words {
            self.as_mut().rust_mut().notice = words;
            self.notice_changed();
        }
    }

    /// The question shown, or taken down with none.
    fn put_up(mut self: Pin<&mut Self>, asked: Option<(Question, Asked)>) {
        let Some((question, asked)) = asked else {
            self.as_mut().rust_mut().asked = None;
            if self.asking {
                self.as_mut().rust_mut().asking = false;
                self.asking_changed();
            }
            return;
        };
        self.as_mut().rust_mut().title = QString::from(question.title.as_str());
        self.as_mut().title_changed();
        self.as_mut().rust_mut().sentences = list(&question.sentences);
        self.as_mut().sentences_changed();
        self.as_mut().rust_mut().caption = QString::from(question.caption.as_str());
        self.as_mut().caption_changed();
        self.as_mut().rust_mut().choices = list(&question.choices);
        self.as_mut().choices_changed();
        self.as_mut().rust_mut().back_index = back_index(&question);
        self.as_mut().back_index_changed();
        self.as_mut().rust_mut().asked = Some(asked);
        self.as_mut().rust_mut().asking = true;
        self.asking_changed();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn begin_marquee(
        mut self: Pin<&mut Self>,
        target: &QString,
        title: &QString,
        system: &QString,
        planet: i32,
        core: &QString,
        face: &QString,
        shader: &QString,
        slot: &QString,
        cover: &QString,
        logo: &QString,
        empty_bios: bool,
    ) {
        let info = launch::MarqueeInfo {
            title: title.to_string(),
            system: system.to_string(),
            planet,
            core: core.to_string(),
            face: face.to_string(),
            shader: shader.to_string(),
            slot: slot.to_string(),
            cover: cover.to_string(),
            logo: logo.to_string(),
            empty_bios,
        };
        let summary = launch::marquee_summary(&info);
        let duration = self.marquee_duration_ms;
        {
            let mut me = self.as_mut().rust_mut();
            me.marquee_target = target.to_string();
            me.marquee_title = title.clone();
            me.marquee_system = system.clone();
            me.marquee_planet = planet;
            me.marquee_core = core.clone();
            me.marquee_face = face.clone();
            me.marquee_shader = shader.clone();
            me.marquee_slot = slot.clone();
            me.marquee_summary = QString::from(summary.as_str());
            me.marquee_cover = cover.clone();
            me.marquee_logo = logo.clone();
            me.marquee_empty_bios = empty_bios;
            me.marquee_elapsed_ms = 0;
            me.marquee_progress = 0.0;
        }
        if duration <= 0 {
            self.as_mut().rust_mut().marquee_shown = false;
            self.as_mut().marquee_changed();
            self.handoff(target.clone(), empty_bios);
            return;
        }
        self.as_mut().rust_mut().marquee_shown = true;
        self.as_mut().marquee_changed();
    }

    pub fn tick_marquee(mut self: Pin<&mut Self>, delta_ms: i32) {
        if !self.marquee_shown {
            return;
        }
        let duration = self.marquee_duration_ms.max(1);
        let elapsed = (self.marquee_elapsed_ms + delta_ms.max(0)).min(duration);
        let progress = (f64::from(elapsed) / f64::from(duration)).clamp(0.0, 1.0);
        {
            let mut me = self.as_mut().rust_mut();
            me.marquee_elapsed_ms = elapsed;
            me.marquee_progress = progress;
        }
        if elapsed >= duration {
            self.finish_marquee();
        } else {
            self.marquee_changed();
        }
    }

    pub fn skip_marquee(self: Pin<&mut Self>) {
        if self.marquee_shown {
            self.finish_marquee();
        }
    }

    pub fn cancel_marquee(mut self: Pin<&mut Self>) {
        if !self.marquee_shown {
            return;
        }
        let target = QString::from(self.marquee_target.as_str());
        {
            let mut me = self.as_mut().rust_mut();
            me.marquee_shown = false;
            me.marquee_elapsed_ms = 0;
            me.marquee_progress = 0.0;
            me.marquee_target.clear();
        }
        self.as_mut().marquee_changed();
        self.dropped(target);
    }

    pub fn handle_marquee_pad(self: Pin<&mut Self>, button: i32, repeat: bool) {
        if repeat || !self.marquee_shown {
            return;
        }
        match button {
            4 => self.skip_marquee(),
            5 => self.cancel_marquee(),
            _ => {}
        }
    }

    fn finish_marquee(mut self: Pin<&mut Self>) {
        let target = QString::from(self.marquee_target.as_str());
        let empty_bios = self.marquee_empty_bios;
        {
            let mut me = self.as_mut().rust_mut();
            me.marquee_shown = false;
            me.marquee_elapsed_ms = 0;
            me.marquee_progress = 1.0;
            me.marquee_target.clear();
        }
        self.as_mut().marquee_changed();
        self.handoff(target, empty_bios);
    }
}
