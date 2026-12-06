use super::qobject;
use super::types_chrome::{
    DesktopPlayingCheat, DesktopPlayingConsoleOption, DesktopPlayingData, DesktopPlayingRewindMark, DesktopPlayingSlot, SessionSnapshot, TOOL_KEYS,
};
use super::workspace::system_core_info;
use crate::library::{LibraryView, ALL};
use crate::pause::Facts as PauseFacts;
use crate::settings_model::qobject::SettingsModel;
use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use emusen_kit_core::settings::RowKind;
use serde_json::{json, Value};

/// Computes structured playing HUD data from the active session and pause facts.
pub fn project_playing(view: &LibraryView, session: &SessionSnapshot, facts: Option<&PauseFacts>) -> DesktopPlayingData {
    let title = if session.game.is_empty() {
        if session.console.is_empty() { String::new() } else { crate::session::console_session_name(&session.console) }
    } else {
        crate::library::title_of(&session.game)
    };
    let console = if session.game.is_empty() {
        view.rows.rows().iter().find(|r| r.key == session.console).map(|r| r.name.clone()).unwrap_or_else(|| session.console.clone())
    } else {
        view.console_of(&session.game)
    };
    let system = if session.game.is_empty() {
        session.console.clone()
    } else {
        view.catalog.games.iter().find(|g| g.path == session.game).and_then(|g| g.system.clone()).unwrap_or_default()
    };
    let (core, planet, _) = system_core_info(view, &system);
    let slots: Vec<DesktopPlayingSlot> = facts
        .map(|f| {
            f.slots
                .iter()
                .map(|s| DesktopPlayingSlot {
                    slot: s.slot as i32,
                    exists: s.exists,
                    when: s.when.clone(),
                    picture: s.picture.clone(),
                    active: s.slot == session.slot,
                })
                .collect()
        })
        .unwrap_or_else(|| {
            (1..=8)
                .map(|slot| DesktopPlayingSlot {
                    slot,
                    exists: false,
                    when: String::new(),
                    picture: String::new(),
                    active: slot as u32 == session.slot,
                })
                .collect()
        });
    let cheats: Vec<DesktopPlayingCheat> = facts
        .map(|f| {
            f.cheats
                .iter()
                .enumerate()
                .map(|(i, c)| DesktopPlayingCheat { index: i as i32, description: c.description.clone(), on: c.on, code: String::new() })
                .collect()
        })
        .unwrap_or_default();
    let console_options: Vec<DesktopPlayingConsoleOption> = facts
        .map(|f| {
            f.cards
                .schema
                .iter()
                .map(|r| {
                    let value = f.cards.value(&r.key);
                    let choices = r.choices.clone().unwrap_or_default();
                    let choice_labels = r.choice_labels.clone().unwrap_or_default();
                    let display_value = choices
                        .iter()
                        .position(|c| c == &value)
                        .and_then(|i| choice_labels.get(i))
                        .cloned()
                        .unwrap_or_else(|| value.clone());
                    DesktopPlayingConsoleOption {
                        key: r.key.clone(),
                        label: r.label.clone(),
                        value,
                        display_value,
                        choice_count: choices.len() as i32,
                        choices,
                        choice_labels,
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let rewind_marks: Vec<DesktopPlayingRewindMark> = facts
        .filter(|f| f.rewind_why.is_none() && !f.held.is_empty())
        .map(|f| {
            crate::reel::marks_of(&f.held, f.now, f.hz)
                .into_iter()
                .map(|m| DesktopPlayingRewindMark {
                    frame: m.frame as f64,
                    label: m.label(),
                    short: m.short(),
                    picture: f.moment_picture(&m),
                    now: m.now,
                })
                .collect()
        })
        .unwrap_or_default();
    let latest_rewind = facts.and_then(|f| f.held.last().copied()).unwrap_or(0);
    let has_rewind = facts.is_some_and(|f| f.rewind_why.is_none() && !f.held.is_empty());

    DesktopPlayingData {
        running: session.running,
        paused: session.paused,
        game: session.game.clone(),
        system,
        title,
        console,
        core,
        planet,
        fps_words: session.fps_words.clone(),
        status: session.status.clone(),
        slot: session.slot as i32,
        speed: session.speed as i32,
        master_cheats: session.master_cheats,
        has_rewind,
        latest_rewind_frame: latest_rewind as f64,
        slots,
        cheats,
        console_options,
        rewind_marks,
    }
}

pub(super) fn build_playing_json(view: &LibraryView, session: &SessionSnapshot, facts: Option<&PauseFacts>) -> String {
    let p = project_playing(view, session, facts);
    let slots: Vec<Value> = p.slots.iter().map(|s| json!({ "slot": s.slot, "exists": s.exists, "when": s.when, "picture": s.picture })).collect();
    let cheats: Vec<Value> = p.cheats.iter().map(|c| json!({ "index": c.index, "description": c.description, "on": c.on })).collect();
    let console_options: Vec<Value> = p
        .console_options
        .iter()
        .map(|o| {
            json!({
                "key": o.key,
                "label": o.label,
                "value": o.value,
                "choices": o.choices,
                "choiceLabels": o.choice_labels,
            })
        })
        .collect();
    json!({
        "running": p.running,
        "paused": p.paused,
        "game": p.game,
        "system": p.system,
        "title": p.title,
        "console": p.console,
        "core": p.core,
        "planet": p.planet,
        "fpsWords": p.fps_words,
        "status": p.status,
        "slot": p.slot,
        "speed": p.speed,
        "masterCheats": p.master_cheats,
        "slots": slots,
        "cheats": cheats,
        "consoleOptions": console_options,
        "hasRewind": p.has_rewind,
        "latestRewindFrame": p.latest_rewind_frame as u64,
    })
    .to_string()
}

pub(super) fn build_settings_json(settings: Option<&SettingsModel>, filter: &str, tool_index: i32) -> String {
    let Some(model) = settings else {
        return json!({
            "section": 0,
            "trailLine": "",
            "heading": "Controllers",
            "canBack": false,
            "toolIndex": tool_index,
            "sections": [],
            "rows": [],
            "asideHeading": "",
            "asideSentence": "",
            "asideLines": [],
            "asideMuted": [],
            "preview": 0,
            "meter": 0.0,
            "caption": "",
            "samples": [],
        })
        .to_string();
    };
    let view = model.view();
    let section_keys = view.section_keys();
    let sections: Vec<Value> = view
        .sections()
        .into_iter()
        .enumerate()
        .filter(|(i, _)| section_keys.get(*i).map(String::as_str) != Some("tools"))
        .map(|(i, name)| json!({ "index": i, "name": name }))
        .collect();
    let shown = model.shown_rows();
    let facets = view.facets();
    let q = filter.trim().to_lowercase();
    let rows: Vec<Value> = shown
        .iter()
        .enumerate()
        .filter(|(_, r)| q.is_empty() || r.label.to_lowercase().contains(&q) || r.value.to_lowercase().contains(&q))
        .map(|(i, r)| {
            let facet = facets.get(i);
            let slider = view.slider(i);
            json!({
                "index": i,
                "id": r.id,
                "label": r.label,
                "value": r.value,
                "about": facet.map_or("", |f| f.about.as_str()),
                "kind": r.kind.index(),
                "isSwitch": facet.is_some_and(|f| f.switch.is_some()),
                "switchOn": facet.is_some_and(|f| f.switch == Some(true)),
                "isChoice": matches!(r.kind, RowKind::Steps),
                "isSlider": matches!(r.kind, RowKind::Slider),
                "isDoor": matches!(r.kind, RowKind::Opens | RowKind::Asks) || (matches!(r.kind, RowKind::Action) && r.value.is_empty()),
                "code": r.code,
                "marked": r.marked,
                "sliderMin": slider.map_or(0.0, |s| s[0]),
                "sliderMax": slider.map_or(1.0, |s| s[1]),
                "sliderStep": slider.map_or(0.1, |s| s[2]),
                "sliderAmount": slider.map_or(0.0, |s| s[3]),
            })
        })
        .collect();
    let trail: Vec<String> = model.trail().iter().map(|t| t.to_string()).collect();
    let lines: Vec<String> = model.pane_lines().iter().map(|t| t.to_string()).collect();
    let muted: Vec<String> = model.pane_muted().iter().map(|t| t.to_string()).collect();
    let samples: Vec<String> = model.samples().iter().map(|t| t.to_string()).collect();
    let focused = *model.focused();
    let aside_heading = usize::try_from(focused).ok().and_then(|i| shown.get(i)).map(|r| r.label.clone()).unwrap_or_default();

    json!({
        "section": *model.section(),
        "trailLine": trail.join(" › "),
        "heading": view.heading(),
        "canBack": !trail.is_empty() || tool_index >= 0,
        "toolIndex": tool_index,
        "sections": sections,
        "rows": rows,
        "focused": focused,
        "asideHeading": aside_heading,
        "asideSentence": model.sentence().to_string(),
        "asideLines": lines,
        "asideMuted": muted,
        "preview": *model.preview(),
        "meter": *model.meter(),
        "caption": model.caption().to_string(),
        "samples": samples,
    })
    .to_string()
}

impl qobject::DesktopModel {
    pub(super) fn clamp_desktop_settings_section(self: Pin<&mut Self>) {
        if self.settings_tool_index >= 0 {
            return;
        }
        if let Some(settings) = unsafe { self.settings.as_mut() } {
            let mut s = unsafe { Pin::new_unchecked(settings) };
            let on_tools = s.view().section_keys().get(*s.section() as usize).map(String::as_str) == Some("tools");
            if on_tools {
                Self::rewind_settings_trail(s.as_mut());
                s.as_mut().set_section(0);
            }
        }
    }

    fn rewind_settings_trail(mut s: Pin<&mut SettingsModel>) {
        for _ in 0..8 {
            if s.trail().is_empty() || !s.as_mut().back() {
                break;
            }
        }
    }

    pub fn open_console_options(mut self: Pin<&mut Self>, key: &QString) {
        let console_id = key.to_string();
        if let Some(settings) = unsafe { self.settings.as_mut() } {
            let mut s = unsafe { Pin::new_unchecked(settings) };
            Self::rewind_settings_trail(s.as_mut());
            if !console_id.is_empty() && console_id != ALL && console_id != crate::library::FAVOURITES && console_id != crate::library::RECENT {
                s.as_mut().open_console(&QString::from(console_id.as_str()));
            } else {
                s.as_mut().set_section(3);
            }
        }
        self.as_mut().set_settings_tool(-1);
        self.as_mut().set_view(2);
    }

    pub fn set_settings_tool(mut self: Pin<&mut Self>, index: i32) {
        if self.settings_tool_index != index {
            self.as_mut().rust_mut().state.settings_tool_index = index;
            self.as_mut().rust_mut().settings_tool_index = index;
            self.as_mut().settings_tool_index_changed();
        }
    }

    pub fn select_settings_section(mut self: Pin<&mut Self>, index: i32) {
        self.as_mut().set_settings_tool(-1);
        if let Some(settings) = unsafe { self.settings.as_mut() } {
            let mut s = unsafe { Pin::new_unchecked(settings) };
            Self::rewind_settings_trail(s.as_mut());
            s.as_mut().set_section(index);
        }
        self.refresh();
    }

    pub fn open_settings_tool(mut self: Pin<&mut Self>, index: i32) {
        let Some(key) = TOOL_KEYS.get(usize::try_from(index).ok().unwrap_or(usize::MAX)).copied() else {
            return;
        };
        if key == "debug" {
            self.as_mut().open_debug();
            return;
        }
        if key == "themes" {
            self.as_mut().set_settings_tool(index);
            self.refresh();
            return;
        }
        self.as_mut().set_settings_tool(-1);
        if let Some(settings) = unsafe { self.settings.as_mut() } {
            let mut s = unsafe { Pin::new_unchecked(settings) };
            Self::rewind_settings_trail(s.as_mut());
            match key {
                "cores" => s.as_mut().set_section(3),
                "shaders" => {
                    if *s.eclipse_shaders() {
                        s.as_mut().open_shaders_door();
                    } else {
                        s.as_mut().set_section(1);
                        s.as_mut().open_shader_consoles(false);
                    }
                }
                "scraper" => {
                    self.as_mut().door_requested(QString::from("scraper"));
                    return;
                }
                _ => s.as_mut().set_section(4),
            }
        }
        self.refresh();
    }

    pub fn settings_back(mut self: Pin<&mut Self>) {
        if self.settings_tool_index >= 0 {
            self.as_mut().set_settings_tool(-1);
            self.refresh();
            return;
        }
        if let Some(settings) = unsafe { self.settings.as_mut() } {
            unsafe { Pin::new_unchecked(settings) }.back();
        }
        self.refresh();
    }

    pub fn settings_choose(self: Pin<&mut Self>, row: i32) {
        if let Some(settings) = unsafe { self.settings.as_mut() } {
            unsafe { Pin::new_unchecked(settings) }.choose(row);
        }
        self.refresh();
    }

    pub fn settings_step(self: Pin<&mut Self>, row: i32, by: i32) {
        if let Some(settings) = unsafe { self.settings.as_mut() } {
            unsafe { Pin::new_unchecked(settings) }.step(row, by);
        }
        self.refresh();
    }

    pub fn settings_slide(self: Pin<&mut Self>, row: i32, amount: f64) {
        if let Some(settings) = unsafe { self.settings.as_mut() } {
            unsafe { Pin::new_unchecked(settings) }.slide(row, amount);
        }
        self.refresh();
    }

    pub fn settings_focus(self: Pin<&mut Self>, row: i32) {
        if let Some(settings) = unsafe { self.settings.as_mut() } {
            unsafe { Pin::new_unchecked(settings) }.set_focused(row);
        }
        self.refresh();
    }

    pub fn handle_settings_door(self: Pin<&mut Self>, name: &QString) {
        self.open_door(&name.to_string());
    }

    pub fn open_door(mut self: Pin<&mut Self>, key: &str) -> bool {
        match key {
            "themes" => {
                self.as_mut().set_settings_tool(5);
                self.refresh();
                true
            }
            "shaders" | "levers" => {
                let Some(settings) = (unsafe { self.settings.as_mut() }) else {
                    return false;
                };
                if !*settings.eclipse_shaders() {
                    return false;
                }
                self.as_mut().set_settings_tool(-1);
                self.as_mut().set_view(2);
                unsafe { Pin::new_unchecked(settings) }.open_shaders_door();
                self.refresh();
                true
            }
            "bindings" | "keyboard" => {
                self.as_mut().set_settings_tool(-1);
                if let Some(settings) = unsafe { self.settings.as_mut() } {
                    let mut s = unsafe { Pin::new_unchecked(settings) };
                    if let Some(row) = s.as_mut().focus_section_row(0, key) {
                        s.as_mut().choose(row as i32);
                    }
                }
                self.refresh();
                true
            }
            "cores" => {
                self.as_mut().select_settings_section(3);
                true
            }
            "library" | "packages" => {
                self.as_mut().select_settings_section(4);
                true
            }
            "cards" => {
                self.as_mut().set_settings_tool(-1);
                self.as_mut().set_view(2);
                let opened = if let Some(settings) = unsafe { self.settings.as_mut() } {
                    let mut s = unsafe { Pin::new_unchecked(settings) };
                    let ready = *s.ready();
                    crate::tools_hub::open_tools_settings("cards", s.as_mut());
                    ready
                } else {
                    false
                };
                self.refresh();
                opened
            }
            "scraper" | "compressed" | "cheats" => {
                self.as_mut().door_requested(QString::from(key));
                true
            }
            "debug" => {
                self.as_mut().open_debug();
                true
            }
            _ => false,
        }
    }

    pub fn playing_data(&self) -> DesktopPlayingData {
        let lib = unsafe { self.library.as_ref() };
        let empty = LibraryView::empty();
        let view = lib.map_or(&empty, |l| l.view());
        let session = self.session_snapshot();
        let facts = if session.card_facts.is_empty() { None } else { Some(PauseFacts::from_json(&session.card_facts)) };
        project_playing(view, &session, facts.as_ref())
    }
}
