use super::*;

impl ShadersBoard {
    pub(super) fn search_placeholder(&self, view: &SettingsView) -> String {
        let cat_count = self.category_counts(view)[self.category];
        if cat_count == 0 {
            return "Search filters".to_owned();
        }
        let tag = match self.category {
            0 => "favourite",
            1 => "CRT",
            2 => "handheld",
            3 => "broadcast",
            4 => "scaling",
            5 => "colour",
            6 => "bezel",
            _ => "console",
        };
        format!("Search {} {tag} filters", crate::words::grouped(cat_count))
    }

    /// Builds decoupled virtualized list JSON strings and lightweight metadata purely from cached memory.
    pub fn to_parts_in_memory(&self, view: &SettingsView, comparing: bool, include_board: bool) -> ShadersParts {
        let emusen_total = self.source_items(view, 0).len();
        let managed_total = view.read.pack.iter().filter(|p| is_managed_pack_rel(p)).count();
        let counts = self.category_counts(view);
        let visible = self.visible_items(view);
        let active_console = self.current_console().to_owned();
        let chosen = view.shader_of(&active_console);
        let stored = self.current_stored(view);
        let is_none = stored == "None" || stored == crate::display::PLAIN;
        let is_pack = pack_preset(&stored).is_some();
        let (_, all_levers) = self.levers_in_memory(view, &stored, &active_console);
        let passes = visible
            .get(self.focused_preset)
            .and_then(|i| i.passes)
            .or_else(|| self.meta_cache.get(&stored).and_then(|m| m.passes));
        let total_settings = all_levers.iter().filter(|l| !l.heading).count();
        let sliders_vec = self.sliders_in_memory(view);
        let display_name = if visible.is_empty() { "No filter".to_owned() } else { SettingsView::shader_name(&stored) };
        let source_words = if is_pack { "From libretro's pack" } else { "Built into EmuSen" };
        let pass_words = passes.map(|p| crate::words::counted(p, "pass", "passes")).unwrap_or_default();
        let settings_words = crate::words::counted(total_settings, "setting", "settings");
        let subtitle = if pass_words.is_empty() {
            format!("{source_words} · {settings_words}")
        } else {
            format!("{source_words} · {pass_words} · {settings_words}")
        };
        let pack_installed = self.has_managed_pack(view);
        let pack_status = if pack_installed {
            let filters_words = crate::words::counted(managed_total, "filter", "filters");
            let size_words = format_bytes(self.pack_bytes);
            if self.pack_date.is_empty() {
                format!("{size_words} on disk · {filters_words}.")
            } else {
                format!("Yours is from {}, {size_words} on disk · {filters_words}.", self.pack_date)
            }
        } else {
            "No shader pack installed in Shaders/pack/.".to_owned()
        };
        let is_crt = stored == "CRT";
        let slider_base = |i: usize, lever: &Lever, val: f64| {
            let is_switch = is_bool_param(lever);
            let is_choice = !lever.choices.is_empty();
            let kind = if is_switch { "switch" } else if is_choice { "choice" } else { "slider" };
            let (low, high) = (lever.range.minimum.min(lever.range.maximum), lever.range.minimum.max(lever.range.maximum));
            let ratio = if high > low { ((val - low) / (high - low)).clamp(0.0, 1.0) } else { 0.0 };
            let shown = format_lever_value(is_crt && !is_pack, lever, val);
            let modified = (val - lever.own).abs() > 1e-6;
            json!({
                "slot": i,
                "id": lever.id,
                "label": lever.label,
                "displayLabel": if modified { format!("{} *", lever.label) } else { lever.label.clone() },
                "kind": kind,
                "isHeading": false,
                "isSlider": !is_switch && !is_choice,
                "isChoice": is_choice,
                "isSwitch": is_switch,
                "on": val >= 0.5,
                "modified": modified,
                "value": shown,
                "ratio": ratio,
                "boxName": format!("shaderSlider.{i}"),
                "ringName": format!("shaderSliderRing.{i}"),
                "labelName": format!("shaderSliderName.{i}"),
                "valName": format!("shaderSliderVal.{i}"),
                "knobName": format!("shaderSliderKnob.{i}"),
            })
        };
        let query = self.param_search.trim().to_lowercase();
        let mut sliders_rows: Vec<Value> = Vec::new();
        if query.is_empty() && all_levers.iter().any(|l| l.heading) {
            let mut slot = 0usize;
            let mut group_idx = 0usize;
            for l in &all_levers {
                if l.heading {
                    sliders_rows.push(json!({
                        "slot": -1,
                        "id": l.id,
                        "label": l.label,
                        "displayLabel": l.label,
                        "kind": "heading",
                        "isHeading": true,
                        "isSlider": false,
                        "isChoice": false,
                        "isSwitch": false,
                        "boxName": format!("shaderGroup.{group_idx}"),
                    }));
                    group_idx += 1;
                } else if !l.choices.is_empty() || is_bool_param(l) || l.range.maximum > l.range.minimum {
                    let v = self.stored_value(view, &active_console, &stored, l);
                    sliders_rows.push(slider_base(slot, l, v));
                    slot += 1;
                }
            }
        } else if query.is_empty() && is_crt && !is_pack && !sliders_vec.is_empty() {
            sliders_rows.push(json!({
                "slot": -1,
                "id": "group:board_priority",
                "label": "BOARD PRIORITY",
                "displayLabel": "BOARD PRIORITY",
                "kind": "heading",
                "isHeading": true,
                "isSlider": false,
                "isChoice": false,
                "isSwitch": false,
                "boxName": "shaderGroup.0",
            }));
            let mut cal_emitted = false;
            for (i, (l, v)) in sliders_vec.iter().enumerate() {
                if !cal_emitted && !CRT_BOARD_ORDER.contains(&l.id.as_str()) {
                    sliders_rows.push(json!({
                        "slot": -1,
                        "id": "group:calibration",
                        "label": "CALIBRATION & OPTICS",
                        "displayLabel": "CALIBRATION & OPTICS",
                        "kind": "heading",
                        "isHeading": true,
                        "isSlider": false,
                        "isChoice": false,
                        "isSwitch": false,
                        "boxName": "shaderGroup.1",
                    }));
                    cal_emitted = true;
                }
                sliders_rows.push(slider_base(i, l, *v));
            }
        } else {
            sliders_rows.extend(sliders_vec.iter().enumerate().map(|(i, (l, v))| slider_base(i, l, *v)));
        }
        let all_levers_mod = all_levers.iter().filter(|l| !l.heading).filter(|l| (self.stored_value(view, &active_console, &stored, l) - l.own).abs() > 1e-6).count();
        let tv_count = self.consoles.iter().filter(|(c, _)| self.tv_consoles.contains(c)).count();
        let hh_count = self.consoles.len().saturating_sub(tv_count);
        let consoles_rows: Vec<Value> = self
            .consoles
            .iter()
            .enumerate()
            .map(|(i, (c, name))| {
                let active_sh = view.shader_of(c);
                let has_ov = view.read.graphics["Consoles"][c]["ScreenFilter"].as_str().is_some()
                    || view.read.graphics["ShaderParameters"][c].as_object().is_some_and(|m| !m.is_empty());
                json!({
                    "index": i,
                    "console": c,
                    "name": name,
                    "isTv": self.tv_consoles.contains(c),
                    "active": i == self.console_index,
                    "activeShader": SettingsView::shader_name(&active_sh),
                    "overridden": has_ov,
                    "rowName": format!("consoleRow.{i}"),
                    "ringName": format!("consoleRowRing.{i}"),
                    "nameName": format!("consoleRowName.{i}"),
                    "shaderName": format!("consoleRowShader.{i}"),
                })
            })
            .collect();
        let categories_rows: Vec<Value> = SHADER_CATEGORIES
            .iter()
            .enumerate()
            .map(|(i, (key, label))| {
                json!({
                    "index": i,
                    "key": key,
                    "name": label,
                    "count": crate::words::grouped(counts[i]),
                    "active": self.category == i && self.folder == 0 && self.source <= 1,
                    "rowName": format!("shaderCat.{i}"),
                    "ringName": format!("shaderCatRing.{i}"),
                    "nameName": format!("shaderCatName.{i}"),
                    "countName": format!("shaderCatCount.{i}"),
                })
            })
            .collect();
        let gpu_cost_of = |passes_opt: Option<usize>, off: bool| -> String {
            if off {
                return "0.0 ms".to_owned();
            }
            match passes_opt.unwrap_or(1) {
                0 => "0.0 ms".to_owned(),
                1 => "0.4 ms".to_owned(),
                2 => "0.6 ms".to_owned(),
                3 => "0.9 ms".to_owned(),
                4 => "1.1 ms".to_owned(),
                5..=6 => "1.8 ms".to_owned(),
                7..=9 => "2.6 ms".to_owned(),
                _ => "3.8 ms".to_owned(),
            }
        };
        let presets_rows: Vec<Value> = visible
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let cached_meta = self.meta_cache.get(&item.stored);
                let meta = preset_row_meta(item, cached_meta);
                let item_off = item.stored == "None" || item.stored == crate::display::PLAIN;
                let item_passes = item.passes.or_else(|| cached_meta.and_then(|m| m.passes));
                let spirv_cached = item.builtin_key.is_some() || cached_meta.is_some_and(|m| m.error.is_none());
                json!({
                    "index": i,
                    "stored": item.stored,
                    "name": item.name,
                    "meta": meta,
                    "gpuCost": gpu_cost_of(item_passes, item_off),
                    "spirvCached": spirv_cached,
                    "spirvLabel": if spirv_cached { "SPIR-V Cached" } else { "Compile on Load" },
                    "favourite": self.is_favourite(&item.stored),
                    "selected": item.stored == chosen,
                    "scanlines": !item_off,
                    "rowName": format!("shaderRow.{i}"),
                    "ringName": format!("shaderRowRing.{i}"),
                    "nameName": format!("shaderRowName.{i}"),
                    "metaName": format!("shaderRowMeta.{i}"),
                    "starName": format!("shaderRowStar.{i}"),
                })
            })
            .collect();
        let all_total = emusen_total + view.read.pack.len();
        let recent_total = self.recent_items(view).len();
        let fav_total = self.source_items(view, 4).len();
        let folders_meta: Vec<Value> = SHADER_FOLDERS
            .iter()
            .enumerate()
            .map(|(i, (key, label))| {
                json!({
                    "index": i,
                    "code": FOLDER_ACTION_BASE + i,
                    "key": key,
                    "label": label,
                    "active": self.folder == i,
                    "ringName": format!("shaderFolderRing.{i}"),
                    "pillName": format!("shaderFolder.{i}"),
                })
            })
            .collect();
        let active_overridden = view.read.graphics["Consoles"][&active_console]["ScreenFilter"].as_str().is_some()
            || view.read.graphics["ShaderParameters"][&active_console].as_object().is_some_and(|m| !m.is_empty());
        let active_is_tv = self.tv_consoles.contains(&active_console);
        let preview_gpu_cost = gpu_cost_of(passes, is_none);
        let preview_spirv = !is_pack || self.meta_cache.get(&stored).is_some_and(|m| m.error.is_none());
        let counter = if visible.is_empty() {
            "0 of 0".to_owned()
        } else {
            format!("{} of {}", crate::words::grouped(self.focused_preset + 1), crate::words::grouped(visible.len()))
        };
        let footer_help = vec![
            json!({ "button": emusen_kit_core::input::UiButton::Accept.index() as i32, "label": "Use shader", "pair": -1 }),
            json!({ "button": emusen_kit_core::input::UiButton::Screensaver.index() as i32, "label": "Hold to see off", "pair": -1 }),
            json!({ "button": emusen_kit_core::input::UiButton::Search.index() as i32, "label": "Favourite", "pair": -1 }),
            json!({ "button": emusen_kit_core::input::UiButton::Random.index() as i32, "label": "Scrub split", "pair": -1 }),
            json!({ "button": emusen_kit_core::input::UiButton::PageUp.index() as i32, "label": "Step split", "pair": emusen_kit_core::input::UiButton::PageDown.index() as i32 }),
            json!({ "button": emusen_kit_core::input::UiButton::Back.index() as i32, "label": "Back", "pair": -1 }),
        ];
        let labels = json!({
            "settings": "Settings & Tools",
            "slash": "/",
            "picture": "Tools",
            "filter": "Shaders",
            "foldersPrefix": "Folders:",
            "tvHeading": format!("TV Consoles ({tv_count})"),
            "hhHeading": format!("Handheld Consoles ({hh_count})"),
            "applyAllTv": "Apply to All TV Consoles",
            "applyAllHandheld": "Apply to All Handhelds",
            "resetConsoleDefault": "Reset Console Default",
            "compareSplit": "Compare Split",
            "stepLeft": "\u{25C0}",
            "stepRight": "\u{25B6}",
            "packTitle": "libretro's shader pack",
            "openFolder": "Open Shaders Folder",
            "removePack": "Remove the pack",
            "downloadPack": "Download pack",
            "updatePack": "Update pack",
            "cancelPack": "Cancel",
            "noFilter": "No filter",
            "rsGlyph": "RS",
            "paramSearchPlaceholder": if self.param_search.is_empty() { "Search parameters\u{2026}".to_owned() } else { self.param_search.clone() },
            "paramReset": "Reset defaults",
            "paramModified": crate::words::counted(all_levers_mod, "modified", "modified"),
            "confirmTitle": "Remove libretro's shader pack?",
            "confirmMessage": "Removes the pack files in your Shaders folder. Built-in EmuSen filters stay.",
            "confirmCancel": "Cancel",
            "confirmOk": "Remove",
            "confirmChoices": ["Cancel", "Remove"],
        });
        let sources_meta = json!([
            {
                "index": 0,
                "text": format!("EmuSen's · {}", crate::words::grouped(emusen_total)),
                "pillName": "sourceTab.0",
                "ringName": "sourceRing.0",
                "textName": "sourceWords.0",
            },
            {
                "index": 1,
                "text": format!("libretro · {}", crate::words::grouped(managed_total)),
                "pillName": "sourceTab.1",
                "ringName": "sourceRing.1",
                "textName": "sourceWords.1",
            },
        ]);
        let extra_sources_meta = json!([
            { "index": 2, "text": format!("All ({})", crate::words::grouped(all_total)), "pillName": "sourceTab.2" },
            { "index": 3, "text": format!("Recent ({recent_total})"), "pillName": "sourceTab.3" },
            { "index": 4, "text": format!("\u{2605} Favorites ({fav_total})"), "pillName": "sourceTab.4" },
        ]);
        let all_sources_meta = json!([
            { "index": 2, "text": format!("All ({})", crate::words::grouped(all_total)), "pillName": "sourceTab.2", "ringName": "sourceRing.2", "textName": "sourceWords.2" },
            { "index": 3, "text": format!("Recent ({recent_total})"), "pillName": "sourceTab.3", "ringName": "sourceRing.3", "textName": "sourceWords.3" },
            { "index": 0, "text": format!("EmuSen's · {}", crate::words::grouped(emusen_total)), "pillName": "sourceTab.0", "ringName": "sourceRing.0", "textName": "sourceWords.0" },
            { "index": 1, "text": format!("libretro · {}", crate::words::grouped(managed_total)), "pillName": "sourceTab.1", "ringName": "sourceRing.1", "textName": "sourceWords.1" },
            { "index": 4, "text": format!("\u{2605} Favorites ({fav_total})"), "pillName": "sourceTab.4", "ringName": "sourceRing.4", "textName": "sourceWords.4" },
        ]);
        let active_console_meta = json!({
            "index": self.console_index,
            "console": active_console,
            "name": self.active_console_name(),
            "isTv": active_is_tv,
            "overridden": active_overridden,
            "activeShader": SettingsView::shader_name(&chosen),
        });
        let empty_list_text = if !visible.is_empty() {
            ""
        } else if self.source == 4 || self.category == 0 {
            "No favourite shaders yet. Press Y on any filter."
        } else if self.source == 3 {
            "No recent shaders for this console yet."
        } else if !self.search.is_empty() {
            "No matching filters."
        } else {
            "No filters in this category."
        };
        let params_empty_text = if !sliders_rows.is_empty() {
            String::new()
        } else if !self.param_search.is_empty() {
            format!("No parameters match \"{}\".", self.param_search)
        } else if is_none {
            "Off renders sharp pixels with no shader parameters.".to_owned()
        } else {
            "This shader exposes no editable parameters.".to_owned()
        };
        let meta = json!({
            "labels": labels,
            "sources": sources_meta,
            "allSources": all_sources_meta,
            "extraSources": extra_sources_meta,
            "folders": folders_meta,
            "consoles": consoles_rows,
            "activeConsole": active_console_meta,
            "packBtn": self.pack_btn,
            "paramBtn": self.param_btn,
            "pack": {
                "installed": pack_installed,
                "status": pack_status,
                "downloading": self.pack_transfer.downloading,
                "extracting": self.pack_transfer.extracting,
                "progressPct": self.pack_transfer.progress_pct,
                "progressWords": self.pack_transfer.progress_words,
                "errorWords": self.pack_transfer.error_words,
            },
            "search": {
                "text": self.search,
                "placeholder": self.search_placeholder(view),
                "hasText": !self.search.is_empty(),
            },
            "params": {
                "search": self.param_search,
                "hasSearch": !self.param_search.is_empty(),
                "total": total_settings,
                "shown": sliders_vec.len(),
                "modified": all_levers_mod,
                "emptyText": params_empty_text,
            },
            "emptyListText": empty_list_text,
            "preview": {
                "activeHeading": display_name,
                "heading": display_name,
                "subtitle": subtitle,
                "gpuCost": preview_gpu_cost,
                "spirvCached": preview_spirv,
                "spirvLabel": if preview_spirv { "SPIR-V Cached" } else { "Compile on Load" },
                "consoleSummary": format!("{} \u{00B7} {subtitle}", self.active_console_name()),
                "splitHint": "RS or LB / RB moves split",
                "percentSign": "%",
                "hasShader": !is_none && !visible.is_empty(),
            },
            "allSettings": {
                "visible": total_settings > 0 && !visible.is_empty(),
                "text": format!("All {} parameters \u{203A}", crate::words::grouped(total_settings)),
            },
            "footerHelp": footer_help,
        });
        let board = if include_board {
            let mut sliders_board = sliders_rows.clone();
            for row in &mut sliders_board {
                let slot = row["slot"].as_i64().unwrap_or(-1);
                row["focused"] = json!(self.focus_zone == 6 && slot == self.focused_slider as i64);
            }
            let mut categories_board = categories_rows.clone();
            for (i, row) in categories_board.iter_mut().enumerate() {
                row["focused"] = json!(self.focus_zone == 8 && self.category == i);
            }
            let mut presets_board = presets_rows.clone();
            for (i, row) in presets_board.iter_mut().enumerate() {
                row["focused"] = json!(self.focus_zone == 4 && self.focused_preset == i);
            }
            let mut sources_board = sources_meta.clone();
            sources_board[0]["active"] = json!(self.source == 0);
            sources_board[0]["focused"] = json!(self.focus_zone == 0 && self.source == 0);
            sources_board[1]["active"] = json!(self.source == 1);
            sources_board[1]["focused"] = json!(self.focus_zone == 0 && self.source == 1);
            let mut consoles_board = consoles_rows.clone();
            for (i, row) in consoles_board.iter_mut().enumerate() {
                row["focused"] = json!(self.focus_zone == 1 && self.console_index == i);
            }
            json!({
                "focusZone": self.focus_zone,
                "consoleIndex": self.console_index,
                "packBtn": self.pack_btn,
                "paramBtn": self.param_btn,
                "labels": labels,
                "focusedPreset": self.focused_preset,
                "sources": sources_board,
                "extraSources": extra_sources_meta,
                "folders": folders_meta,
                "consoles": consoles_board,
                "activeConsole": active_console_meta,
                "categories": categories_board,
                "pack": {
                    "installed": pack_installed,
                    "status": pack_status,
                    "downloading": self.pack_transfer.downloading,
                    "extracting": self.pack_transfer.extracting,
                    "progressPct": self.pack_transfer.progress_pct,
                    "progressWords": self.pack_transfer.progress_words,
                    "errorWords": self.pack_transfer.error_words,
                    "openFocused": self.focus_zone == 2 && self.pack_btn == 0,
                    "removeFocused": self.focus_zone == 2 && self.pack_btn == 1,
                    "actionFocused": self.focus_zone == 2 && self.pack_btn == 2,
                },
                "search": {
                    "text": self.search,
                    "placeholder": self.search_placeholder(view),
                    "hasText": !self.search.is_empty(),
                    "focused": self.focus_zone == 3,
                },
                "params": {
                    "search": self.param_search,
                    "hasSearch": !self.param_search.is_empty(),
                    "total": total_settings,
                    "shown": sliders_rows.len(),
                    "modified": all_levers_mod,
                    "searchFocused": self.focus_zone == 5 && self.param_btn == 0,
                    "resetFocused": self.focus_zone == 5 && self.param_btn == 1,
                    "emptyText": params_empty_text,
                },
                "presets": presets_board,
                "emptyListText": empty_list_text,
                "preview": {
                    "split": self.split,
                    "comparing": comparing,
                    "afterLabel": if comparing || is_none || visible.is_empty() { "No filter".to_owned() } else { display_name.clone() },
                    "heading": display_name,
                    "subtitle": subtitle,
                    "splitHint": "RS or LB / RB moves split",
                    "hasFiltered": !comparing && !is_none && !visible.is_empty(),
                },
                "sliders": sliders_board,
                "allSettings": {
                    "visible": total_settings > 0 && !visible.is_empty(),
                    "text": format!("All {} parameters \u{203A}", crate::words::grouped(total_settings)),
                    "focused": self.focus_zone == 7,
                },
                "counter": counter,
                "confirmOpen": self.confirm_remove,
                "footerHelp": footer_help,
            })
        } else {
            Value::Null
        };
        ShadersParts {
            presets_json: Value::Array(presets_rows).to_string(),
            categories_json: Value::Array(categories_rows).to_string(),
            sliders_json: Value::Array(sliders_rows).to_string(),
            meta,
            board,
        }
    }

    pub fn to_json(&mut self, view: &SettingsView, platform_library: &str, comparing: bool) -> Value {
        if !platform_library.is_empty() {
            if let Ok(p) = emusen_platform_client::Platform::load(platform_library) {
                for item in self.visible_items(view).iter().take(24) {
                    if item.builtin_key.is_none() {
                        self.ensure_meta_on(view, Some(&p), platform_library, &item.stored);
                    }
                }
                let stored = self.current_stored(view);
                if pack_preset(&stored).is_some() {
                    self.ensure_meta_on(view, Some(&p), platform_library, &stored);
                }
            }
        }
        self.to_parts_in_memory(view, comparing, true).board
    }
}

fn preset_row_meta(item: &ShaderItem, cached: Option<&PresetMeta>) -> String {
    if item.builtin_key.is_some() {
        return if item.settings_count > 0 {
            format!("Built into EmuSen · {}", crate::words::counted(item.settings_count, "setting", "settings"))
        } else {
            "Built into EmuSen".to_owned()
        };
    }
    if let Some(meta) = cached {
        if meta.error.is_some() {
            return "Could not read preset".to_owned();
        }
        if let Some(passes) = meta.passes {
            let tier = match passes {
                1 => "Very light",
                2..=3 => "Light",
                4..=7 => "Medium",
                _ => "Heavy",
            };
            return format!("{tier} · {}", crate::words::counted(passes, "pass", "passes"));
        }
    }
    "libretro's pack".to_owned()
}
