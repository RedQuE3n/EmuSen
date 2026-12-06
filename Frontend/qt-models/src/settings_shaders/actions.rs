use super::*;

impl ShadersBoard {
    pub fn nav(&mut self, view: &SettingsView, _platform_library: &str, dx: i32, dy: i32) -> ShadersOutcome {
        self.nav_in_memory(view, dx, dy)
    }

    /// Moves focus using only cached metadata so GUI navigation never blocks on shader file I/O.
    pub fn nav_in_memory(&mut self, view: &SettingsView, dx: i32, dy: i32) -> ShadersOutcome {
        let sliders_len = self.sliders_in_memory(view).len();
        let visible_len = self.visible_items(view).len();
        let stored = self.current_stored(view);
        let console = self.current_console().to_owned();
        let total_settings = self.levers_in_memory(view, &stored, &console).1.iter().filter(|l| !l.heading).count();
        let has_remove = self.has_managed_pack(view) && !self.pack_transfer.is_busy();
        match self.focus_zone {
            0 => {
                if dx < 0 {
                    if self.source > 0 {
                        self.set_source_in_memory(view, self.source - 1);
                    } else {
                        self.focus_zone = 1;
                    }
                    return ShadersOutcome::Changed;
                }
                if dx > 0 {
                    if self.source < LAST_SOURCE {
                        self.set_source_in_memory(view, self.source + 1);
                    } else {
                        self.focus_zone = 5;
                    }
                    return ShadersOutcome::Changed;
                }
                if dy > 0 {
                    self.focus_zone = ZONE_FOLDERS;
                    return ShadersOutcome::Changed;
                }
            }
            ZONE_FOLDERS => {
                if dx < 0 {
                    if self.folder > 0 {
                        self.set_category_in_memory(view, FOLDER_ACTION_BASE + self.folder - 1);
                    } else {
                        self.focus_zone = 1;
                    }
                    return ShadersOutcome::Changed;
                }
                if dx > 0 {
                    if self.folder + 1 < SHADER_FOLDERS.len() {
                        self.set_category_in_memory(view, FOLDER_ACTION_BASE + self.folder + 1);
                    } else {
                        self.focus_zone = 5;
                    }
                    return ShadersOutcome::Changed;
                }
                if dy < 0 {
                    self.focus_zone = 0;
                    return ShadersOutcome::Changed;
                }
                if dy > 0 {
                    self.focus_zone = 3;
                    return ShadersOutcome::Changed;
                }
            }
            1 => {
                if dy < 0 && self.console_index > 0 {
                    self.set_console_in_memory(view, self.console_index - 1);
                    return ShadersOutcome::Changed;
                }
                if dy > 0 {
                    if self.console_index + 1 < self.consoles.len() {
                        self.set_console_in_memory(view, self.console_index + 1);
                    } else {
                        self.focus_zone = 2;
                        self.pack_btn = 0;
                    }
                    return ShadersOutcome::Changed;
                }
                if dx > 0 {
                    self.focus_zone = if visible_len > 0 { 4 } else { 3 };
                    return ShadersOutcome::Changed;
                }
            }
            2 => {
                if dy < 0 {
                    if self.pack_btn == 2 {
                        self.pack_btn = 0;
                    } else {
                        self.focus_zone = 1;
                    }
                    return ShadersOutcome::Changed;
                }
                if dy > 0 && self.pack_btn != 2 {
                    self.pack_btn = 2;
                    return ShadersOutcome::Changed;
                }
                if dx < 0 && has_remove && self.pack_btn == 1 {
                    self.pack_btn = 0;
                    return ShadersOutcome::Changed;
                }
                if dx > 0 {
                    if has_remove && self.pack_btn == 0 {
                        self.pack_btn = 1;
                    } else {
                        self.focus_zone = if visible_len > 0 { 4 } else { 3 };
                    }
                    return ShadersOutcome::Changed;
                }
            }
            3 => {
                if dx < 0 {
                    self.focus_zone = 1;
                    return ShadersOutcome::Changed;
                }
                if dx > 0 {
                    self.focus_zone = 5;
                    return ShadersOutcome::Changed;
                }
                if dy < 0 {
                    self.focus_zone = ZONE_FOLDERS;
                    return ShadersOutcome::Changed;
                }
                if dy > 0 {
                    self.focus_zone = 8;
                    return ShadersOutcome::Changed;
                }
            }
            8 => {
                if dx < 0 {
                    if self.category > 0 {
                        self.set_category_in_memory(view, self.category - 1);
                    } else {
                        self.focus_zone = 1;
                    }
                    return ShadersOutcome::Changed;
                }
                if dx > 0 {
                    if self.category + 1 < SHADER_CATEGORIES.len() {
                        self.set_category_in_memory(view, self.category + 1);
                    } else {
                        self.focus_zone = 5;
                    }
                    return ShadersOutcome::Changed;
                }
                if dy < 0 {
                    self.focus_zone = 3;
                    return ShadersOutcome::Changed;
                }
                if dy > 0 && visible_len > 0 {
                    self.focus_zone = 4;
                    return ShadersOutcome::Changed;
                }
            }
            4 => {
                if dy < 0 {
                    if self.focused_preset > 0 {
                        self.focused_preset -= 1;
                        self.sync_preview_stored_in_memory(view);
                    } else {
                        self.focus_zone = 8;
                    }
                    return ShadersOutcome::Changed;
                }
                if dy > 0 && self.focused_preset + 1 < visible_len {
                    self.focused_preset += 1;
                    self.sync_preview_stored_in_memory(view);
                    return ShadersOutcome::Changed;
                }
                if dx < 0 {
                    self.focus_zone = 1;
                    return ShadersOutcome::Changed;
                }
                if dx > 0 {
                    self.focus_zone = if sliders_len > 0 {
                        self.focused_slider = 0;
                        6
                    } else if total_settings > 0 {
                        5
                    } else {
                        5
                    };
                    return ShadersOutcome::Changed;
                }
            }
            5 => {
                if dy < 0 {
                    self.focus_zone = if visible_len > 0 { 8 } else { 3 };
                    return ShadersOutcome::Changed;
                }
                if dx < 0 {
                    if self.param_btn > 0 {
                        self.param_btn = 0;
                    } else {
                        self.focus_zone = if visible_len > 0 { 4 } else { 3 };
                    }
                    return ShadersOutcome::Changed;
                }
                if dx > 0 && self.param_btn == 0 {
                    self.param_btn = 1;
                    return ShadersOutcome::Changed;
                }
                if dy > 0 && sliders_len > 0 {
                    self.focused_slider = 0;
                    self.focus_zone = 6;
                    return ShadersOutcome::Changed;
                }
            }
            6 => {
                if dy < 0 {
                    if self.focused_slider > 0 {
                        self.focused_slider -= 1;
                    } else {
                        self.focus_zone = 5;
                    }
                    return ShadersOutcome::Changed;
                }
                if dy > 0 {
                    if self.focused_slider + 1 < sliders_len {
                        self.focused_slider += 1;
                    } else if total_settings > 0 {
                        self.focus_zone = 7;
                    }
                    return ShadersOutcome::Changed;
                }
                if dx < 0 {
                    self.focus_zone = if visible_len > 0 { 4 } else { 1 };
                    return ShadersOutcome::Changed;
                }
            }
            7 => {
                if dy < 0 {
                    self.focus_zone = if sliders_len > 0 {
                        self.focused_slider = sliders_len - 1;
                        6
                    } else {
                        5
                    };
                    return ShadersOutcome::Changed;
                }
                if dx < 0 {
                    self.focus_zone = 4;
                    return ShadersOutcome::Changed;
                }
            }
            _ => {}
        }
        ShadersOutcome::None
    }

    pub fn set_source_in_memory(&mut self, view: &SettingsView, source: usize) {
        self.source = source.min(LAST_SOURCE);
        self.focused_preset = 0;
        self.sync_preview_stored_in_memory(view);
    }

    pub fn set_source(&mut self, view: &SettingsView, platform_library: &str, source: usize) {
        self.source = source.min(LAST_SOURCE);
        self.focused_preset = 0;
        self.sync_preview_stored(view, platform_library);
    }

    pub fn set_category_in_memory(&mut self, view: &SettingsView, cat: usize) {
        if cat == ACTION_OPEN_ALL_PARAMS {
            self.focus_zone = 7;
            return;
        }
        if cat == ACTION_APPLY_ALL_TV {
            self.focus_zone = 9;
            return;
        }
        if cat == ACTION_APPLY_ALL_HANDHELD {
            self.focus_zone = 10;
            return;
        }
        if cat == ACTION_RESET_CONSOLE_DEFAULT {
            self.focus_zone = 11;
            return;
        }
        if cat >= FOLDER_ACTION_BASE && cat < FOLDER_ACTION_BASE + SHADER_FOLDERS.len() {
            self.folder = cat - FOLDER_ACTION_BASE;
            self.focused_preset = 0;
            self.sync_preview_stored_in_memory(view);
            return;
        }
        self.folder = 0;
        self.category = cat.min(SHADER_CATEGORIES.len() - 1);
        self.focused_preset = 0;
        self.sync_preview_stored_in_memory(view);
    }

    pub fn set_category(&mut self, view: &SettingsView, platform_library: &str, cat: usize) {
        if cat >= FOLDER_ACTION_BASE {
            self.set_category_in_memory(view, cat);
            return;
        }
        self.folder = 0;
        self.category = cat.min(SHADER_CATEGORIES.len() - 1);
        self.focused_preset = 0;
        self.sync_preview_stored(view, platform_library);
    }

    pub fn set_scope_in_memory(&mut self, view: &SettingsView, scope: usize) {
        self.scope = scope.min(1);
        self.sync_preview_stored_in_memory(view);
    }

    pub fn set_scope(&mut self, view: &SettingsView, platform_library: &str, scope: usize) {
        self.scope = scope.min(1);
        self.sync_preview_stored(view, platform_library);
    }

    pub fn step_console_in_memory(&mut self, view: &SettingsView, by: i32) -> bool {
        if self.consoles.len() < 2 {
            return false;
        }
        self.console_index = wrapped(self.console_index, by, self.consoles.len());
        self.scope = 1;
        self.sync_preview_stored_in_memory(view);
        true
    }

    pub fn step_console(&mut self, view: &SettingsView, platform_library: &str, by: i32) -> bool {
        if self.consoles.len() < 2 {
            return false;
        }
        self.console_index = wrapped(self.console_index, by, self.consoles.len());
        self.scope = 1;
        self.sync_preview_stored(view, platform_library);
        true
    }

    pub fn apply_current(&self, view: &mut SettingsView) -> Outcome {
        let Some(stored) = self.preview_stored.clone() else { return Outcome::Nothing };
        let targets: Vec<String> = if self.scope == 0 {
            self.consoles.iter().filter(|(c, _)| pack_preset(&stored).is_some() || view.builtin(c, &stored).is_some()).map(|(c, _)| c.clone()).collect()
        } else {
            self.active_console().map(|c| vec![c.to_owned()]).unwrap_or_default()
        };
        if targets.is_empty() {
            return Outcome::Nothing;
        }
        let mut all = Vec::new();
        for c in targets {
            let outcome = view.apply_shader_choice(&c, &stored);
            if matches!(outcome, Outcome::All(_)) {
                all.push(Outcome::Reread);
            }
        }
        let saved = Outcome::Saved(Model::Graphics, view.read.graphics.clone());
        if all.is_empty() { saved } else { Outcome::All(vec![saved, Outcome::Reread]) }
    }

    /// Applies the currently focused/active shader to every TV console (`tv_group == true`) or every handheld (`false`).
    pub fn apply_to_group(&self, view: &mut SettingsView, tv_group: bool) -> Outcome {
        let Some(stored) = self.preview_stored.clone() else { return Outcome::Nothing };
        let targets: Vec<String> = self
            .consoles
            .iter()
            .filter(|(c, _)| self.tv_consoles.contains(c) == tv_group)
            .filter(|(c, _)| pack_preset(&stored).is_some() || view.builtin(c, &stored).is_some())
            .map(|(c, _)| c.clone())
            .collect();
        if targets.is_empty() {
            return Outcome::Nothing;
        }
        let mut needs_reread = false;
        for c in targets {
            let outcome = view.apply_shader_choice(&c, &stored);
            if matches!(outcome, Outcome::All(_)) {
                needs_reread = true;
            }
        }
        let saved = Outcome::Saved(Model::Graphics, view.read.graphics.clone());
        if needs_reread { Outcome::All(vec![saved, Outcome::Reread]) } else { saved }
    }

    /// Clears per-console shader and parameter overrides for the active console back to defaults.
    pub fn reset_console_default(&mut self, view: &mut SettingsView) -> Outcome {
        let console = self.current_console().to_owned();
        let mut dirty = false;
        if let Some(cons) = view.read.graphics.get_mut("Consoles").and_then(Value::as_object_mut) {
            if let Some(entry) = cons.get_mut(&console).and_then(Value::as_object_mut) {
                if entry.remove("ScreenFilter").is_some() {
                    dirty = true;
                }
            }
        }
        if let Some(params) = view.read.graphics.get_mut("ShaderParameters").and_then(Value::as_object_mut) {
            if params.remove(&console).is_some() {
                dirty = true;
            }
        }
        if !dirty {
            return Outcome::Nothing;
        }
        self.sync_preview_stored_in_memory(view);
        Outcome::Saved(Model::Graphics, view.read.graphics.clone())
    }

    /// True when the managed libretro pack directory holds files or entries under `pack/`.
    pub fn has_managed_pack(&self, view: &SettingsView) -> bool {
        self.pack_bytes > 0 || view.read.pack.iter().any(|p| is_managed_pack_rel(p))
    }

    pub fn accept(&mut self, view: &mut SettingsView, _platform_library: &str) -> ShadersOutcome {
        match self.focus_zone {
            2 => {
                if self.pack_btn == 2 {
                    if self.pack_transfer.is_busy() {
                        ShadersOutcome::CancelPackTransfer
                    } else {
                        ShadersOutcome::StartPackDownload
                    }
                } else if self.pack_btn == 1 && self.has_managed_pack(view) && !self.pack_transfer.is_busy() {
                    self.confirm_remove = true;
                    ShadersOutcome::Changed
                } else {
                    ShadersOutcome::OpenFolder
                }
            }
            3 => ShadersOutcome::Search {
                title: "Search filters".to_owned(),
                prompt: self.search_placeholder(view),
                start: self.search.clone(),
            },
            5 => {
                if self.param_btn == 1 {
                    let out = self.reset_params_in_memory(view);
                    if out == Outcome::Nothing { ShadersOutcome::None } else { ShadersOutcome::Saved(out) }
                } else {
                    ShadersOutcome::SearchParams {
                        title: "Search parameters".to_owned(),
                        prompt: "Words in a parameter's name.".to_owned(),
                        start: self.param_search.clone(),
                    }
                }
            }
            6 => {
                if let Some((_, _, out)) = self.step_slider_in_memory(view, self.focused_slider, 1) {
                    ShadersOutcome::Saved(out)
                } else {
                    ShadersOutcome::None
                }
            }
            7 => {
                let stored = self.current_stored(view);
                let console = self.current_console().to_owned();
                if view.shader_of(&console) != stored {
                    view.apply_shader_choice(&console, &stored);
                }
                self.return_params = true;
                ShadersOutcome::OpenSettingsPage { console, stored, return_row: self.return_row }
            }
            9 | 10 => {
                let tv_group = self.focus_zone == 9;
                self.focus_zone = 4;
                let out = self.apply_to_group(view, tv_group);
                if out == Outcome::Nothing { ShadersOutcome::Changed } else { ShadersOutcome::Saved(out) }
            }
            11 => {
                self.focus_zone = 4;
                let out = self.reset_console_default(view);
                if out == Outcome::Nothing { ShadersOutcome::Changed } else { ShadersOutcome::Saved(out) }
            }
            0 | 1 | 4 | 8 | ZONE_FOLDERS => {
                let outcome = self.apply_current(view);
                if outcome == Outcome::Nothing { ShadersOutcome::None } else { ShadersOutcome::Saved(outcome) }
            }
            _ => ShadersOutcome::None,
        }
    }

    pub fn reset_params_in_memory(&self, view: &mut SettingsView) -> Outcome {
        let console = self.current_console().to_owned();
        let stored = self.current_stored(view);
        let levers = self.levers_in_memory(view, &stored, &console).1;
        let mut removed = false;
        if let Some(cons) = view.read.graphics.get_mut("ShaderParameters").and_then(Value::as_object_mut) {
            if let Some(sh) = cons.get_mut(&console).and_then(Value::as_object_mut) {
                removed = sh.remove(&stored).is_some();
                if sh.is_empty() {
                    cons.remove(&console);
                }
            }
        }
        if !removed {
            return Outcome::Nothing;
        }
        let mut all = vec![Outcome::Saved(Model::Graphics, view.read.graphics.clone())];
        for l in levers.into_iter().filter(|l| !l.heading) {
            all.push(Outcome::Lever { console: console.clone(), id: l.id, value: l.own as f32 });
        }
        Outcome::All(all)
    }

    pub fn toggle_favourite(&mut self, view: &SettingsView, platform_library: &str) -> bool {
        let Some(stored) = self.preview_stored.clone() else { return false };
        if let Some(pos) = self.favourites.iter().position(|f| f == &stored) {
            self.favourites.remove(pos);
        } else {
            self.favourites.push(stored);
        }
        if !platform_library.is_empty() {
            if let Ok(p) = emusen_platform_client::Platform::load(platform_library) {
                let _ = save_favourites_on(&p, &self.favourites);
            }
        }
        self.sync_preview_stored(view, platform_library);
        true
    }

    /// Toggles favourite state in memory and returns `(favourites, loaded_from_disk)` for persistence gating.
    pub fn toggle_favourite_in_memory(&mut self, view: &SettingsView) -> Option<(Vec<String>, bool)> {
        let stored = self.preview_stored.clone()?;
        let added = if let Some(pos) = self.favourites.iter().position(|f| f == &stored) {
            self.favourites.remove(pos);
            false
        } else {
            self.favourites.push(stored.clone());
            true
        };
        if !self.favourites_loaded {
            self.pending_fav_deltas.insert(stored, added);
        }
        self.sync_preview_stored_in_memory(view);
        Some((self.favourites.clone(), self.favourites_loaded))
    }

    pub fn step_split(&mut self, delta: f64) -> bool {
        let next = (self.split + delta).clamp(0.05, 0.95);
        if (next - self.split).abs() < 1e-6 {
            return false;
        }
        self.split = next;
        true
    }

    pub fn set_split(&mut self, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let next = value.clamp(0.05, 0.95);
        if (next - self.split).abs() < 1e-6 {
            return false;
        }
        self.split = next;
        true
    }

    pub fn step_slider_in_memory(&mut self, view: &mut SettingsView, slot: usize, by: i32) -> Option<(String, f32, Outcome)> {
        let sliders = self.sliders_in_memory(view);
        let (lever, now) = sliders.get(slot)?;
        let next = if is_bool_param(lever) {
            if *now >= 0.5 { 0.0 } else { 1.0 }
        } else if !lever.choices.is_empty() {
            let cur = (*now).round().max(0.0) as usize;
            wrapped(cur, by, lever.choices.len()) as f64
        } else {
            lever.range.stepped(*now, by)
        };
        self.commit_slider(view, lever, next)
    }

    pub fn step_slider(&mut self, view: &mut SettingsView, platform_library: &str, slot: usize, by: i32) -> Option<(String, f32, Outcome)> {
        let sliders = self.sliders(view, platform_library);
        let (lever, now) = sliders.get(slot)?;
        let next = lever.range.stepped(*now, by);
        self.commit_slider(view, lever, next)
    }

    pub(super) fn commit_slid_norm(&self, view: &mut SettingsView, sliders: Vec<(Lever, f64)>, slot: usize, norm: f64) -> Option<(String, f32, Outcome)> {
        if !norm.is_finite() {
            return None;
        }
        let (lever, _) = sliders.get(slot)?;
        let (low, high) = (lever.range.minimum.min(lever.range.maximum), lever.range.minimum.max(lever.range.maximum));
        let raw = low + norm.clamp(0.0, 1.0) * (high - low);
        let next = if lever.range.step > 0.0 {
            let steps = ((raw - low) / lever.range.step).round();
            (low + steps * lever.range.step).clamp(low, high)
        } else {
            raw.clamp(low, high)
        };
        self.commit_slider(view, lever, next)
    }

    pub fn slide_slider_in_memory(&mut self, view: &mut SettingsView, slot: usize, norm: f64) -> Option<(String, f32, Outcome)> {
        let sliders = self.sliders_in_memory(view);
        self.commit_slid_norm(view, sliders, slot, norm)
    }

    pub fn slide_slider(&mut self, view: &mut SettingsView, platform_library: &str, slot: usize, norm: f64) -> Option<(String, f32, Outcome)> {
        let sliders = self.sliders(view, platform_library);
        self.commit_slid_norm(view, sliders, slot, norm)
    }

    pub(super) fn commit_slider(&self, view: &mut SettingsView, lever: &Lever, value: f64) -> Option<(String, f32, Outcome)> {
        let stored = self.current_stored(view);
        let console = self.current_console().to_owned();
        let targets: Vec<String> = if self.scope == 0 {
            self.consoles.iter().map(|(c, _)| c.clone()).collect()
        } else {
            vec![console]
        };
        let mut all = Vec::new();
        for c in targets {
            let one = view.store_lever_for(&c, &stored, lever, value);
            if let Outcome::All(parts) = one {
                for part in parts {
                    if !matches!(part, Outcome::Saved(..)) {
                        all.push(part);
                    }
                }
            }
        }
        all.insert(0, Outcome::Saved(Model::Graphics, view.read.graphics.clone()));
        Some((lever.id.clone(), value as f32, Outcome::All(all)))
    }

}
