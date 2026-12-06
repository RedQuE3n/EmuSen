use super::qobject;
use super::state::{filter_core_rows, media_keys_of, strip_engine_suffix, Caller, CoreSettingsState, EditScope};
use crate::session_model::qobject::SessionModel;
use crate::settings_shown::planet_of;
use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use emusen_crystal_client::shapes::SettingRow;
use emusen_crystal_client::{Api, Runtime, Scope};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

macro_rules! set_prop {
    ($self:expr, $field:ident, $val:expr, $sig:ident) => {{
        let v = $val;
        if $self.$field != v {
            $self.as_mut().rust_mut().$field = v;
            $self.as_mut().$sig();
        }
    }};
}

impl qobject::CoreSettingsModel {
    fn open_runtime(mut self: Pin<&mut Self>) -> Option<Runtime> {
        if let Some(rt) = &self.runtime {
            return Some(rt.clone());
        }
        let lib = self.platform_library.to_string();
        if lib.is_empty() {
            return None;
        }
        let platform = emusen_platform_client::Platform::load(&lib).ok()?;
        let config = crate::clients::runtime_config(&platform, &self.cores.to_string()).ok()?;
        let api = Api::load(&lib).ok()?;
        let rt = crate::clients::runtime(&api, &config).ok()?.0;
        self.as_mut().rust_mut().runtime = Some(rt.clone());
        Some(rt)
    }

    fn load_from_world(world_path: &str, system: &str, core_hint: &str) -> Option<(String, String, String, String, i32, bool, Vec<SettingRow>, BTreeMap<String, String>)> {
        let raw = std::fs::read_to_string(world_path).ok()?;
        let doc: Value = serde_json::from_str(&raw).ok()?;
        let systems = doc.get("systems").and_then(Value::as_array)?;
        let sys_entry = systems.iter().find(|s| {
            let id = s["id"].as_str().unwrap_or("");
            let con = s["console"].as_str().unwrap_or("");
            let disp = s["display_name"].as_str().unwrap_or("");
            id.eq_ignore_ascii_case(system) || con.eq_ignore_ascii_case(system) || disp.eq_ignore_ascii_case(system)
        })?;
        let console_key = sys_entry["console"].as_str().filter(|c| !c.is_empty()).unwrap_or(system).to_owned();
        let console_name = sys_entry["display_name"]
            .as_str()
            .filter(|d| !d.is_empty())
            .or_else(|| sys_entry["name"].as_str())
            .unwrap_or(&console_key)
            .to_owned();
        let first_engine = sys_entry["engines"].as_array().and_then(|a| a.first()).and_then(Value::as_str).unwrap_or("").to_owned();
        let engine_id = if !core_hint.is_empty() { core_hint.to_owned() } else { first_engine };
        let cores = doc.get("cores").and_then(Value::as_array);
        let core_entry = cores.and_then(|arr| {
            arr.iter().find(|c| {
                c["engine"].as_str().is_some_and(|e| e.eq_ignore_ascii_case(&engine_id))
                    || c["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(&engine_id))
            })
        });
        let is_libretro = core_entry.is_some_and(|c| c.get("libretro").is_some_and(|v| !v.is_null()));
        let shown_name = core_entry
            .and_then(|c| c["name"].as_str())
            .filter(|n| !n.is_empty())
            .map(strip_engine_suffix)
            .unwrap_or_else(|| strip_engine_suffix(&engine_id));
        let planet = planet_of(&shown_name, is_libretro, !shown_name.is_empty());

        let schema_obj = doc.get("schema").and_then(Value::as_object);
        let rows_val = schema_obj.and_then(|m| {
            m.get(&format!("{console_key}/{engine_id}"))
                .or_else(|| m.get(&format!("{console_key}/{shown_name}")))
                .or_else(|| m.get(&console_key))
        });
        let raw_rows: Vec<SettingRow> = rows_val.and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let schema = filter_core_rows(raw_rows, &HashSet::new());
        let mut values = BTreeMap::new();
        if let Some(stored) = doc.get("settings").and_then(|s| s.get(&console_key)).and_then(Value::as_object) {
            for (k, v) in stored {
                if let Some(s) = v.as_str() {
                    values.insert(k.clone(), s.to_owned());
                }
            }
        }
        Some((console_key, console_name, shown_name, engine_id, planet, is_libretro, schema, values))
    }

    fn load_context(mut self: Pin<&mut Self>, caller: Caller, system: &str, core_hint: &str, game_path: &str, game_title: &str, live: bool) {
        let mut st = CoreSettingsState {
            open: true,
            caller,
            system: system.to_owned(),
            console_key: system.to_owned(),
            console_name: system.to_owned(),
            core_name: strip_engine_suffix(core_hint),
            engine_id: core_hint.to_owned(),
            game_path: game_path.to_owned(),
            game_title: game_title.to_owned(),
            planet: planet_of(&strip_engine_suffix(core_hint), false, !core_hint.is_empty()),
            is_libretro: false,
            live,
            scope: EditScope::Console,
            focus_zone: 1,
            active_category_index: 0,
            focused_row_index: 0,
            schema: Vec::new(),
            console_values: BTreeMap::new(),
            game_values: BTreeMap::new(),
            notice: String::new(),
        };

        let test_json = self.test_schema_json.to_string();
        if !test_json.trim().is_empty() {
            if let Ok(parsed) = serde_json::from_str::<Vec<SettingRow>>(&test_json) {
                st.schema = filter_core_rows(parsed, &HashSet::new());
            }
        } else {
            let live_rt = if live {
                // Safety: session is bound to the window's SessionModel while alive.
                unsafe { self.session.as_ref() }.and_then(SessionModel::active_runtime_session)
            } else {
                None
            };

            let world_path = self.world.to_string();
            if let Some((rt, sid)) = live_rt {
                if let Ok(info) = rt.session_info(sid) {
                    st.console_key = info.console.clone();
                    st.system = info.system.clone();
                    st.engine_id = info.engine.clone();
                    if let Ok(systems) = rt.systems() {
                        if let Some(sys) = systems.iter().find(|s| s.id.eq_ignore_ascii_case(&info.system) || s.console.eq_ignore_ascii_case(&info.console)) {
                            if !sys.display_name.is_empty() {
                                st.console_name = sys.display_name.clone();
                            } else if !sys.name.is_empty() {
                                st.console_name = sys.name.clone();
                            }
                        }
                    }
                    let cores = rt.cores().unwrap_or_default();
                    let shown = crate::clients::engine_shown(&info.engine, &cores);
                    st.core_name = strip_engine_suffix(&shown.name);
                    st.is_libretro = shown.libretro;
                    st.planet = planet_of(&st.core_name, shown.libretro, !st.core_name.is_empty());
                    let raw = rt.settings_schema(sid, None, None).unwrap_or_default();
                    let media = media_keys_of(&rt, &st.console_key, &raw);
                    st.schema = filter_core_rows(raw, &media);
                    for r in &st.schema {
                        if let Ok(Some(v)) = rt.settings_get(sid, Scope::Console, None, &r.key) {
                            st.console_values.insert(r.key.clone(), v);
                        }
                        if !st.game_path.is_empty() {
                            if let Ok(Some(v)) = rt.game_setting_get(&st.game_path, &r.key) {
                                st.game_values.insert(r.key.clone(), v);
                            }
                        }
                    }
                }
            } else if !world_path.is_empty() {
                if let Some((ck, cn, core_n, eng, planet, lr, schema, vals)) = Self::load_from_world(&world_path, system, core_hint) {
                    st.console_key = ck;
                    st.console_name = cn;
                    st.core_name = core_n;
                    st.engine_id = eng;
                    st.planet = planet;
                    st.is_libretro = lr;
                    st.schema = schema;
                    st.console_values = vals;
                }
            } else if let Some(rt) = self.as_mut().open_runtime() {
                let systems = rt.systems().unwrap_or_default();
                if let Some(sys) = systems.iter().find(|s| {
                    s.id.eq_ignore_ascii_case(system)
                        || s.console.eq_ignore_ascii_case(system)
                        || s.display_name.eq_ignore_ascii_case(system)
                        || s.name.eq_ignore_ascii_case(system)
                }) {
                    st.console_key = crate::consoles::settings_console(sys).to_owned();
                    st.console_name = if !sys.display_name.is_empty() { sys.display_name.clone() } else { sys.name.clone() };
                    if st.engine_id.is_empty() {
                        st.engine_id = rt
                            .settings_get(0, Scope::Console, Some(&st.console_key), crate::consoles::ENGINE_KEY)
                            .ok()
                            .flatten()
                            .filter(|v| !v.is_empty())
                            .or_else(|| sys.engines.first().cloned())
                            .unwrap_or_default();
                    }
                }
                let cores = rt.cores().unwrap_or_default();
                if !st.engine_id.is_empty() {
                    let shown = crate::clients::engine_shown(&st.engine_id, &cores);
                    st.core_name = strip_engine_suffix(&shown.name);
                    st.is_libretro = shown.libretro;
                    st.planet = planet_of(&st.core_name, shown.libretro, !st.core_name.is_empty());
                }
                let engine_arg = (!st.engine_id.is_empty()).then_some(st.engine_id.as_str());
                let raw = rt.settings_schema(0, Some(&st.console_key), engine_arg).unwrap_or_default();
                let media = media_keys_of(&rt, &st.console_key, &raw);
                st.schema = filter_core_rows(raw, &media);
                for r in &st.schema {
                    if let Ok(Some(v)) = rt.settings_get(0, Scope::Console, Some(&st.console_key), &r.key) {
                        st.console_values.insert(r.key.clone(), v);
                    }
                    if !st.game_path.is_empty() {
                        if let Ok(Some(v)) = rt.game_setting_get(&st.game_path, &r.key) {
                            st.game_values.insert(r.key.clone(), v);
                        }
                    }
                }
            }
        }

        if !st.game_path.is_empty() && (live || !st.game_values.is_empty()) {
            st.scope = EditScope::Game;
        }
        st.focus_zone = if st.schema.is_empty() { 0 } else { 1 };
        self.as_mut().rust_mut().state = st;
        self.publish();
    }

    fn persist_setting(mut self: Pin<&mut Self>, key: &str, value: Option<&str>) {
        let scope_game = self.state.scope == EditScope::Game;
        let console_key = self.state.console_key.clone();
        let game_path = self.state.game_path.clone();
        let live = self.state.live;
        if live {
            // Safety: session is bound to the window's live SessionModel when open in Pause.
            if let Some(session) = unsafe { self.session.as_mut() } {
                let mut pinned = unsafe { Pin::new_unchecked(session) };
                if pinned.as_ref().active_runtime_session().is_some() {
                    if let Err(e) = pinned.as_ref().apply_core_setting(scope_game, key, value) {
                        self.as_mut().rust_mut().state.notice = format!("Could not apply {key}: {e}");
                    } else {
                        pinned.as_mut().refresh_facts();
                    }
                    return;
                }
            }
        }
        if !self.world.is_empty() || !self.test_schema_json.is_empty() {
            return;
        }
        if let Some(rt) = self.as_mut().open_runtime() {
            let res = if scope_game && !game_path.is_empty() {
                rt.game_setting_set(&game_path, key, value)
            } else {
                rt.settings_set(0, Scope::Console, Some(&console_key), key, value)
            };
            if let Err(e) = res {
                self.as_mut().rust_mut().state.notice = format!("Could not save {key}: {e}");
            }
        }
    }

    fn publish(mut self: Pin<&mut Self>) {
        let (cats_json, rows_json, focused_json, counter) = {
            let mut r = self.as_mut().rust_mut();
            let c = r.state.categories_json();
            let rows = r.state.rows_json();
            let f = r.state.focused_row_json();
            let cnt = r.state.counter_text();
            (c, rows, f, cnt)
        };
        let open = self.state.open;
        let caller = QString::from(self.state.caller.as_str());
        let system = QString::from(self.state.system.as_str());
        let console_name = QString::from(self.state.console_name.as_str());
        let core_name = QString::from(self.state.core_name.as_str());
        let game_title = QString::from(self.state.game_title.as_str());
        let eyebrow = QString::from(self.state.caller.eyebrow());
        let header_title = QString::from(self.state.header_title().as_str());
        let planet = self.state.planet;
        let is_libretro = self.state.is_libretro;
        let live = self.state.live;
        let can_toggle = self.state.can_toggle_scope();
        let scope = QString::from(self.state.scope.as_str());
        let scope_is_game = self.state.scope == EditScope::Game;
        let scope_label = QString::from(self.state.scope_label().as_str());
        let focus_zone = self.state.focus_zone;
        let active_cat = self.state.active_category_index as i32;
        let focused_row = self.state.focused_row_index as i32;
        let help = QString::from(self.state.help_json().as_str());
        let notice = QString::from(self.state.notice.as_str());

        set_prop!(self, caller, caller, caller_changed);
        set_prop!(self, system, system, system_changed);
        set_prop!(self, console_name, console_name, console_name_changed);
        set_prop!(self, core_name, core_name, core_name_changed);
        set_prop!(self, game_title, game_title, game_title_changed);
        set_prop!(self, eyebrow, eyebrow, eyebrow_changed);
        set_prop!(self, header_title, header_title, header_title_changed);
        set_prop!(self, planet, planet, planet_changed);
        set_prop!(self, is_libretro, is_libretro, is_libretro_changed);
        set_prop!(self, live, live, live_changed);
        set_prop!(self, can_toggle_scope, can_toggle, can_toggle_scope_changed);
        set_prop!(self, scope, scope, scope_changed);
        set_prop!(self, scope_is_game, scope_is_game, scope_is_game_changed);
        set_prop!(self, scope_label, scope_label, scope_label_changed);
        set_prop!(self, focus_zone, focus_zone, focus_zone_changed);
        set_prop!(self, active_category_index, active_cat, active_category_index_changed);
        set_prop!(self, focused_row_index, focused_row, focused_row_index_changed);
        set_prop!(self, categories_json, QString::from(cats_json.as_str()), categories_json_changed);
        set_prop!(self, rows_json, QString::from(rows_json.as_str()), rows_json_changed);
        set_prop!(self, focused_row_json, QString::from(focused_json.as_str()), focused_row_json_changed);
        set_prop!(self, help_json, help, help_json_changed);
        set_prop!(self, counter_text, QString::from(counter.as_str()), counter_text_changed);
        set_prop!(self, notice, notice, notice_changed);
        set_prop!(self, open, open, open_changed);
    }

    pub fn open_live(self: Pin<&mut Self>, system: &QString, core_name: &QString, game_path: &QString, game_title: &QString) {
        self.load_context(Caller::Pause, &system.to_string(), &core_name.to_string(), &game_path.to_string(), &game_title.to_string(), true);
    }

    pub fn open_for_core(self: Pin<&mut Self>, system: &QString, core_name: &QString) {
        self.load_context(Caller::Cores, &system.to_string(), &core_name.to_string(), "", "", false);
    }

    pub fn open_for_console(self: Pin<&mut Self>, system: &QString) {
        self.load_context(Caller::Settings, &system.to_string(), "", "", "", false);
    }

    pub fn toggle_scope(mut self: Pin<&mut Self>) {
        if self.as_mut().rust_mut().state.toggle_scope() {
            self.publish();
        }
    }

    pub fn step_category(mut self: Pin<&mut Self>, delta: i32) {
        if self.as_mut().rust_mut().state.step_category(delta) {
            self.publish();
        }
    }

    pub fn select_category(mut self: Pin<&mut Self>, index: i32) {
        if index >= 0 && self.as_mut().rust_mut().state.select_category(index as usize) {
            self.publish();
        }
    }

    pub fn select_row(mut self: Pin<&mut Self>, index: i32) {
        if index < 0 {
            return;
        }
        {
            let mut r = self.as_mut().rust_mut();
            r.state.focus_zone = 1;
            r.state.focused_row_index = index as usize;
            r.state.notice.clear();
        }
        self.publish();
    }

    pub fn move_focus(mut self: Pin<&mut Self>, delta: i32) {
        if self.as_mut().rust_mut().state.move_focus(delta) {
            self.publish();
        }
    }

    pub fn move_zone(mut self: Pin<&mut Self>, delta: i32) {
        if self.as_mut().rust_mut().state.move_zone(delta) {
            self.publish();
        }
    }

    pub fn step_value(mut self: Pin<&mut Self>, delta: i32) {
        let idx = self.state.focused_row_index;
        self.as_mut().step_row(idx as i32, delta);
    }

    pub fn step_row(mut self: Pin<&mut Self>, index: i32, delta: i32) {
        if index < 0 {
            return;
        }
        self.as_mut().rust_mut().state.focus_zone = 1;
        self.as_mut().rust_mut().state.focused_row_index = index as usize;
        if let Some((key, val)) = self.as_mut().rust_mut().state.step_row_value(index as usize, delta) {
            self.as_mut().persist_setting(&key, Some(&val));
            self.as_mut().setting_changed(QString::from(key.as_str()), QString::from(val.as_str()));
        }
        self.publish();
    }

    pub fn activate_current(mut self: Pin<&mut Self>) {
        if self.state.focus_zone == 0 {
            self.as_mut().move_zone(1);
            return;
        }
        self.step_value(1);
    }

    pub fn activate_row(self: Pin<&mut Self>, index: i32) {
        self.step_row(index, 1);
    }

    pub fn set_choice_value(mut self: Pin<&mut Self>, value: &QString) {
        let val = value.to_string();
        if let Some((key, applied)) = self.as_mut().rust_mut().state.set_focused_value(&val) {
            self.as_mut().persist_setting(&key, Some(&applied));
            self.as_mut().setting_changed(QString::from(key.as_str()), QString::from(applied.as_str()));
        }
        self.publish();
    }

    pub fn reset_current(mut self: Pin<&mut Self>) {
        if let Some(key) = self.as_mut().rust_mut().state.reset_focused() {
            self.as_mut().persist_setting(&key, None);
            let default_val = self.state.effective_value(&key, self.state.schema.iter().find(|r| r.key == key).and_then(|r| r.default.as_deref()));
            self.as_mut().setting_changed(QString::from(key.as_str()), QString::from(default_val.as_str()));
        }
        self.publish();
    }

    pub fn reset_all(mut self: Pin<&mut Self>) {
        let keys = self.as_mut().rust_mut().state.reset_all_unlocked();
        for key in keys {
            self.as_mut().persist_setting(&key, None);
        }
        self.publish();
    }

    pub fn close(mut self: Pin<&mut Self>) {
        if !self.open {
            return;
        }
        let caller = QString::from(self.state.caller.as_str());
        self.as_mut().rust_mut().state.open = false;
        self.as_mut().publish();
        self.closed(caller);
    }

    pub fn handle_key(mut self: Pin<&mut Self>, key: i32, _modifiers: i32) -> bool {
        const KEY_ESCAPE: i32 = 0x0100_0000;
        const KEY_BACKSPACE: i32 = 0x0100_0003;
        const KEY_RETURN: i32 = 0x0100_0004;
        const KEY_ENTER: i32 = 0x0100_0005;
        const KEY_LEFT: i32 = 0x0100_0012;
        const KEY_UP: i32 = 0x0100_0013;
        const KEY_RIGHT: i32 = 0x0100_0014;
        const KEY_DOWN: i32 = 0x0100_0015;
        const KEY_PAGE_UP: i32 = 0x0100_0016;
        const KEY_PAGE_DOWN: i32 = 0x0100_0017;
        match key {
            KEY_UP => {
                self.move_focus(-1);
                true
            }
            KEY_DOWN => {
                self.move_focus(1);
                true
            }
            KEY_LEFT => {
                if self.state.focus_zone == 1 {
                    self.step_value(-1);
                }
                true
            }
            KEY_RIGHT => {
                if self.state.focus_zone == 0 {
                    self.move_zone(1);
                } else {
                    self.step_value(1);
                }
                true
            }
            KEY_RETURN | KEY_ENTER => {
                self.activate_current();
                true
            }
            KEY_PAGE_UP => {
                self.step_category(-1);
                true
            }
            KEY_PAGE_DOWN => {
                self.step_category(1);
                true
            }
            KEY_ESCAPE | KEY_BACKSPACE => {
                self.close();
                true
            }
            _ => false,
        }
    }

    pub fn handle_action(self: Pin<&mut Self>, key: &QString) {
        match key.to_string().as_str() {
            "resetCurrent" => self.reset_current(),
            "resetAll" => self.reset_all(),
            "prevCategory" => self.step_category(-1),
            "nextCategory" => self.step_category(1),
            "toggleScope" => self.toggle_scope(),
            _ => {}
        }
    }
}
