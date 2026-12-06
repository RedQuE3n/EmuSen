use super::qobject;
use crate::consoles_source::ConsolesClients;
use crate::help::Screen;
use crate::help_model::shown_screen;
use crate::settings::{self, SettingsView};
use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::{QByteArray, QHash, QHashPair_i32_QByteArray, QList, QModelIndex, QString, QStringList, QVariant};
use emusen_platform_client::net::Download;
use std::sync::{atomic::{AtomicBool, Ordering}, Arc};

pub struct SettingsModelRust {
    pub(super) platform_library: QString,
    pub(super) cores: QString,
    pub(super) world: QString,
    pub(super) open: bool,
    pub(super) facts: QString,
    pub(super) sections: QStringList,
    pub(super) section: i32,
    pub(super) trail: QStringList,
    pub(super) focused: i32,
    pub(super) sentence: QString,
    pub(super) pane_lines: QStringList,
    pub(super) pane_muted: QStringList,
    pub(super) sentence_tone: i32,
    pub(super) line_tones: Vec<i32>,
    pub(super) preview: i32,
    pub(super) caption: QString,
    pub(super) meter: f64,
    pub(super) samples: QStringList,
    pub(super) sample_scales: Vec<f64>,
    pub(super) ready: bool,
    pub(super) text_size: QString,
    pub(super) light: bool,
    pub(super) appearance_tone: QString,
    pub(super) reduced_motion: bool,
    pub(super) swap_buttons: bool,
    pub(super) controller_family: i32,
    pub(super) controller_notices: bool,
    pub(super) rumble: bool,
    pub(super) volume: f64,
    pub(super) output: QString,
    pub(super) sync_to_display: bool,
    pub(super) pause_in_background: bool,
    pub(super) show_fps: bool,
    pub(super) show_status_text: bool,
    pub(super) show_status_bar: bool,
    pub(super) navigation_volume: f64,
    pub(super) play_hours: i32,
    pub(super) guide_chords: bool,
    pub(super) game_mode: bool,
    pub(super) help: i32,
    pub(super) problem: QString,
    pub(super) view: SettingsView,
    pub(super) rows: Vec<settings::Row>,
    /// The reads asked for, so an older read that finishes late is dropped.
    pub(super) asked: u64,
    /// The scrape mutations asked for, so an older scrape task finishing late is dropped.
    pub(super) scrape_asked: u64,
    /// The theme mutations asked for, so an older theme write finishing late skips stale state updates.
    pub(super) theme_write_gen: u64,
    /// The typing prompts asked for, so a deferred `typeWords` from a closed prompt is dropped.
    pub(super) type_asked: u64,
    /// Whether the last read asked for is still to come back.
    pub(super) reading: bool,
    pub(super) read_in_flight: usize,
    pub(super) reread_pending: usize,
    pub(super) game_pads: u64,
    pub(super) bindings_shown: bool,
    pub(super) bindings_keys: bool,
    pub(super) bindings_from_card: bool,
    pub(super) bindings_pad: QString,
    pub(super) pad_meta: QVariant,
    pub(super) pad_svg: QString,
    pub(super) pad_focus: i32,
    pub(super) pad_header_focus: i32,
    pub(super) pad_left_scroll_y: f64,
    pub(super) pad_right_scroll_y: f64,
    pub(super) pad_left_rows: QString,
    pub(super) pad_right_rows: QString,
    pub(super) pad_meta_json: String,
    pub(super) drawing: QString,
    pub(super) drawing_controls: QStringList,
    pub(super) drawing_texts: QStringList,
    pub(super) drawing_focus: i32,
    pub(super) drawing_held: QStringList,
    pub(super) drawing_pushes: QVariant,
    pub(super) tester_back: bool,
    pub(super) tester_hold_ms: i32,
    pub(super) binding_tabs: QStringList,
    pub(super) binding_caption: QString,
    pub(super) listening: bool,
    pub(super) listening_pad: bool,
    pub(super) testing: bool,
    pub(super) card_controllers: QString,
    pub(super) card_settings: QString,
    pub(super) typing: bool,
    pub(super) typing_title: QString,
    pub(super) typing_prompt: QString,
    pub(super) typing_secret: bool,
    pub(super) built_ins: QStringList,
    pub(super) themed_settings: bool,
    pub(super) eclipse_shaders: bool,
    pub(super) shaders_shown: bool,
    pub(super) shaders_loading: bool,
    pub(super) shaders_board: QString,
    pub(super) shaders_help: QString,
    pub(super) shaders_meta: QVariant,
    pub(super) shaders_presets_json: QString,
    pub(super) shaders_categories_json: QString,
    pub(super) shaders_sliders_json: QString,
    pub(super) shaders_split: f64,
    pub(super) shaders_comparing: bool,
    pub(super) shaders_focus_zone: i32,
    pub(super) shaders_focused_preset: i32,
    pub(super) shaders_focused_slider: i32,
    pub(super) shaders_confirm_open: bool,
    pub(super) shaders_source_idx: i32,
    pub(super) shaders_category_idx: i32,
    pub(super) shaders_counter: QString,
    pub(super) shaders_meta_json: String,
    pub(super) shaders_open_gen: u64,
    pub(super) shaders_meta_gen: u64,
    pub(super) shader_preview_feed: u64,
    pub(super) shader_preview_source: QString,
    pub(super) shader_preview_pending: bool,
    pub(super) shaders_search_is_params: bool,
    pub(super) shaders_pack_url: QString,
    pub(super) shaders_pack_gen: u64,
    pub(super) shaders_pack_commit_gen: u64,
    pub(super) shaders_pack_removing: bool,
    pub(super) shaders_pack_job: Option<PackJob>,
    pub(super) shaders_state: Option<crate::settings_shaders::ShadersBoard>,
    pub(super) shader_preview: crate::shader_preview::ShaderPreview,
    pub(super) saves_shown: bool,
    pub(super) saves_meta: QVariant,
    pub(super) saves_meta_json: String,
    pub(super) clients: ConsolesClients,
    /// The page's question waiting for typed words.
    pub(super) typed_for: Option<crate::settings_controllers::Typed>,
    /// Each pad's buttons at the last read of the seats, so a press listened for is the one newly down.
    pub(super) pressed: Vec<(u64, u64)>,
    /// A value saved since Settings opened, told as `saved` when it closes.
    pub(super) saved_since_open: bool,
}

pub(super) struct PackJob {
    pub(super) download: Arc<Download>,
    pub(super) cancelled: Arc<AtomicBool>,
}

pub(super) fn list(words: impl Iterator<Item = String>) -> QStringList {
    let mut out = QList::<QString>::default();
    for w in words {
        out.append(QString::from(w.as_str()));
    }
    QStringList::from(&out)
}

impl Drop for SettingsModelRust {
    fn drop(&mut self) {
        if let Some(job) = self.shaders_pack_job.take() {
            job.cancelled.store(true, Ordering::Release);
            job.download.cancel();
        }
        self.shader_preview.release();
    }
}

impl Default for SettingsModelRust {
    fn default() -> Self {
        let view = SettingsView::new();
        SettingsModelRust {
            platform_library: QString::default(),
            cores: QString::default(),
            world: QString::default(),
            open: false,
            saved_since_open: false,
            facts: QString::default(),
            sections: list(view.sections().into_iter()),
            section: 0,
            trail: QStringList::default(),
            focused: 0,
            sentence: QString::default(),
            pane_lines: QStringList::default(),
            pane_muted: QStringList::default(),
            sentence_tone: 0,
            line_tones: Vec::new(),
            preview: 0,
            caption: QString::default(),
            meter: 0.0,
            samples: QStringList::default(),
            sample_scales: Vec::new(),
            ready: false,
            text_size: QString::default(),
            light: false,
            appearance_tone: QString::from("night"),
            reduced_motion: false,
            swap_buttons: false,
            controller_family: -1,
            controller_notices: false,
            rumble: false,
            volume: 1.0,
            output: QString::default(),
            sync_to_display: true,
            pause_in_background: true,
            show_fps: false,
            show_status_text: false,
            show_status_bar: false,
            navigation_volume: 1.0,
            play_hours: 0,
            guide_chords: false,
            game_mode: false,
            help: shown_screen(Screen::Settings),
            problem: QString::default(),
            rows: view.rows(),
            view,
            asked: 0,
            scrape_asked: 0,
            theme_write_gen: 0,
            type_asked: 0,
            reading: false,
            read_in_flight: 0,
            reread_pending: 0,
            game_pads: 0,
            bindings_shown: false,
            bindings_keys: false,
            bindings_from_card: false,
            bindings_pad: QString::default(),
            pad_meta: QVariant::default(),
            pad_svg: QString::default(),
            pad_focus: 0,
            pad_header_focus: -1,
            pad_left_scroll_y: 0.0,
            pad_right_scroll_y: 0.0,
            pad_left_rows: QString::from("[]"),
            pad_right_rows: QString::from("[]"),
            pad_meta_json: String::new(),
            drawing: QString::default(),
            drawing_controls: QStringList::default(),
            drawing_texts: QStringList::default(),
            drawing_focus: -1,
            drawing_held: QStringList::default(),
            drawing_pushes: QVariant::from(&QList::<f64>::default()),
            tester_back: false,
            tester_hold_ms: 0,
            binding_tabs: QStringList::default(),
            binding_caption: QString::default(),
            listening: false,
            listening_pad: false,
            testing: false,
            card_controllers: QString::default(),
            card_settings: QString::default(),
            typing: false,
            typing_title: QString::default(),
            typing_prompt: QString::default(),
            typing_secret: false,
            built_ins: QStringList::default(),
            themed_settings: false,
            eclipse_shaders: true,
            shaders_shown: false,
            shaders_loading: false,
            shaders_board: QString::from("{}"),
            shaders_help: QString::from("[]"),
            shaders_meta: QVariant::default(),
            shaders_presets_json: QString::from("[]"),
            shaders_categories_json: QString::from("[]"),
            shaders_sliders_json: QString::from("[]"),
            shaders_split: 0.5,
            shaders_comparing: false,
            shaders_focus_zone: 4,
            shaders_focused_preset: 0,
            shaders_focused_slider: 0,
            shaders_confirm_open: false,
            shaders_source_idx: 0,
            shaders_category_idx: 1,
            shaders_counter: QString::default(),
            shaders_meta_json: String::new(),
            shaders_open_gen: 0,
            shaders_meta_gen: 0,
            shader_preview_feed: 0,
            shader_preview_source: QString::default(),
            shader_preview_pending: false,
            shaders_search_is_params: false,
            shaders_pack_url: QString::default(),
            shaders_pack_gen: 0,
            saves_shown: false,
            saves_meta: QVariant::default(),
            saves_meta_json: String::new(),
            shaders_pack_commit_gen: 0,
            shaders_pack_removing: false,
            shaders_pack_job: None,
            shaders_state: None,
            shader_preview: crate::shader_preview::ShaderPreview::default(),
            clients: ConsolesClients::default(),
            typed_for: None,
            pressed: Vec::new(),
        }
    }
}

impl cxx_qt::Initialize for qobject::SettingsModel {
    fn initialize(mut self: Pin<&mut Self>) {
        self.as_mut()
            .on_open_changed(|mut model| {
                if model.open {
                    model.read_if_named();
                } else {
                    let was_typing = {
                        let mut r = model.as_mut().rust_mut();
                        r.scrape_asked = r.scrape_asked.wrapping_add(1);
                        r.type_asked = r.type_asked.wrapping_add(1);
                        r.view.scrape.pending_user = None;
                        r.typed_for = None;
                        let was = r.typing || r.typing_secret;
                        r.typing = false;
                        r.typing_secret = false;
                        was
                    };
                    if was_typing {
                        model.as_mut().asked();
                    }
                    if model.view.consoles_with_games() {
                        model.as_mut().rust_mut().view.reset_consoles_filter();
                        model.as_mut().shown(true);
                    }
                    if std::mem::take(&mut model.as_mut().rust_mut().saved_since_open) {
                        model.as_mut().saved();
                    }
                    model.as_mut().close_shaders_state();
                }
            })
            .release();
        self.as_mut().on_platform_library_changed(|model| model.read_if_named()).release();
        self.as_mut()
            .on_facts_changed(|mut model| {
                let facts = serde_json::from_str(&model.facts.to_string()).unwrap_or(serde_json::Value::Null);
                model.as_mut().rust_mut().view.facts = facts;
                model.shown(false);
            })
            .release();
        self.as_mut()
            .on_section_changed(|mut model| {
                model.as_mut().close_shaders_state();
                let section = model.section.max(0) as usize;
                model.as_mut().rust_mut().view.choose_section(section);
                model.shown(true);
            })
            .release();
        self.as_mut()
            .on_game_mode_changed(|model| {
                if model.ready {
                    model.applied();
                }
            })
            .release();
        self.as_mut()
            .on_game_pads_changed(|mut model| {
                model.as_mut().settle_pads();
                model.seats_changed();
            })
            .release();
        self.as_mut()
            .on_built_ins_changed(|model| {
                if !model.platform_library.is_empty() {
                    model.refresh();
                }
            })
            .release();
        self.as_mut()
            .on_themed_settings_changed(|mut model| {
                let themed = model.themed_settings;
                model.as_mut().rust_mut().view.themed_settings = themed;
                if !themed && matches!(model.view.page(), Some(settings::Page::Themes)) {
                    if let Some(row) = model.as_mut().rust_mut().view.back() {
                        model.as_mut().shown(true);
                        model.as_mut().set_focused(row as i32);
                        model.refocus(row as i32);
                        return;
                    }
                }
                model.shown(false);
            })
            .release();
        self.as_mut()
            .on_eclipse_shaders_changed(|mut model| {
                let eclipse = model.eclipse_shaders;
                model.as_mut().rust_mut().view.eclipse = eclipse;
                model.shown(false);
            })
            .release();
        self.on_focused_changed(|mut model| {
            let focused = model.focused.max(0) as usize;
            model.as_mut().rust_mut().view.focused_row = focused;
            let help = shown_screen(model.view.help());
            if model.help != help {
                model.as_mut().rust_mut().help = help;
                model.as_mut().help_changed();
            }
            model.pane();
        })
        .release();
    }
}

const LABEL: i32 = 0;
const VALUE: i32 = 1;
const SENTENCE: i32 = 2;
const KIND: i32 = 3;
const HELD: i32 = 4;
const MARKED: i32 = 5;
const KEY: i32 = 6;
const MINIMUM: i32 = 7;
const MAXIMUM: i32 = 8;
const STEP: i32 = 9;
const AMOUNT: i32 = 10;
const CODE: i32 = 11;

impl qobject::SettingsModel {
    pub fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(row) = self.rows.get(index.row() as usize) else { return QVariant::default() };
        let text = |s: &str| QVariant::from(&QString::from(s));
        match role {
            LABEL => text(&row.label),
            VALUE => text(&row.value),
            SENTENCE => text(&self.view.pane(index.row() as usize).sentence),
            KIND => QVariant::from(&(row.kind.index() as i32)),
            HELD => QVariant::from(&row.held),
            MARKED => QVariant::from(&row.marked),
            KEY => text(&row.id),
            CODE => QVariant::from(&row.code),
            MINIMUM..=AMOUNT => self.view.slider(index.row() as usize).map_or_else(QVariant::default, |s| QVariant::from(&s[(role - MINIMUM) as usize])),
            _ => QVariant::default(),
        }
    }

    pub fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
        for (role, name) in [(LABEL, "label"), (VALUE, "value"), (SENTENCE, "sentence"), (KIND, "kind"), (HELD, "held"), (MARKED, "marked"), (KEY, "key")]
            .into_iter()
            .chain([(MINIMUM, "minimum"), (MAXIMUM, "maximum"), (STEP, "step"), (AMOUNT, "amount"), (CODE, "code")])
        {
            roles.insert(role, QByteArray::from(name));
        }
        roles
    }

    pub fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.rows.len() as i32
    }

    /// The screen's view as the rows were last told from it, for a theme's read-only view (EmuSen_Qt.md §3.2, `Settings`).
    pub fn view(&self) -> &SettingsView {
        &self.view
    }

    /// The rows shown, as the list's roles give them.
    pub fn shown_rows(&self) -> &[settings::Row] {
        &self.rows
    }

    pub fn line_tone(&self, index: i32) -> i32 {
        usize::try_from(index).ok().and_then(|i| self.line_tones.get(i)).copied().unwrap_or(0)
    }

    pub fn sample_scale(&self, index: i32) -> f64 {
        usize::try_from(index).ok().and_then(|i| self.sample_scales.get(i)).copied().unwrap_or(1.0)
    }

    /// Formats typed text for the typing overlay, masking characters when `secret` is true.
    pub fn typing_display(&self, text: &QString, secret: bool) -> QString {
        if secret {
            QString::from("•".repeat(text.to_string().chars().count()).as_str())
        } else {
            text.clone()
        }
    }
}
