use super::*;

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const PACK_SUBDIR: &str = "pack";

/// True when a `DIR_SHADERS`-relative path has only normal segments and stays within `DIR_SHADERS`.
pub fn is_safe_pack_rel(rel: &str) -> bool {
    if rel.is_empty() || rel.starts_with(['/', '\\']) || rel.contains('\0') {
        return false;
    }
    if rel.split(['/', '\\']).any(|part| part.is_empty() || part == "." || part == "..") {
        return false;
    }
    std::path::Path::new(rel).components().all(|c| matches!(c, std::path::Component::Normal(_)))
}

/// True when a `DIR_SHADERS`-relative path belongs to the managed libretro pack folder.
pub fn is_managed_pack_rel(rel: &str) -> bool {
    is_safe_pack_rel(rel) && (rel.starts_with("pack/") || rel.starts_with("pack\\"))
}

/// True when a stored filter reference points inside the managed libretro pack folder.
pub fn is_managed_pack_stored(stored: &str) -> bool {
    pack_preset(stored).is_some_and(is_managed_pack_rel)
}


impl ShadersBoard {
    /// Removes only the managed `DIR_SHADERS/pack/` subtree on a background worker thread without following symlinks.
    pub fn remove_pack_dir(dir: &std::path::Path) -> Result<(), String> {
        if dir.file_name().and_then(|n| n.to_str()) != Some(PACK_SUBDIR) {
            return Ok(());
        }
        if let Ok(meta) = std::fs::symlink_metadata(dir) {
            if !meta.file_type().is_symlink() && meta.file_type().is_dir() {
                std::fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    /// Drops cached metadata for managed `slang:pack/...` presets before reloading an updated pack.
    pub fn clear_managed_meta_cache(&mut self) {
        self.meta_cache.retain(|k, _| !is_managed_pack_stored(k));
    }

    /// Prunes managed `slang:pack/...` entries from memory, favourites, and graphics config; returns whether `graphics` changed.
    pub fn finish_remove_pack(&mut self, view: &mut SettingsView) -> bool {
        view.read.pack.retain(|p| !is_managed_pack_rel(p));
        view.read.levers.retain(|k, _| !is_managed_pack_stored(k));
        self.clear_managed_meta_cache();
        self.favourites.retain(|s| !is_managed_pack_stored(s));
        self.pending_fav_deltas.retain(|k, _| !is_managed_pack_stored(k));
        let dirty = clear_managed_pack_graphics(&mut view.read.graphics);
        self.pack_bytes = 0;
        self.pack_date.clear();
        self.confirm_remove = false;
        if self.pack_btn == 1 {
            self.pack_btn = 0;
        }
        self.set_source_in_memory(view, 0);
        dirty
    }

    /// Deletes `DIR_SHADERS/pack/` on disk and writes pruned favourites and graphics config.
    pub fn persist_remove_pack(
        platform: Option<&emusen_platform_client::Platform>,
        pack_dir: Option<std::path::PathBuf>,
        favs_loaded: bool,
        favs: &[String],
        pending_deltas: &std::collections::BTreeMap<String, bool>,
        graphics_dirty: bool,
        graphics_doc: &Value,
    ) -> Result<(), String> {
        let dir = pack_dir.or_else(|| platform.and_then(|p| scan_pack_dir_on(p).0));
        if let Some(dir) = dir {
            Self::remove_pack_dir(&dir)?;
        }
        if let Some(p) = platform {
            let mut next_favs = if favs_loaded {
                favs.to_vec()
            } else {
                merge_fav_deltas(load_favourites_on(p), pending_deltas.clone())
            };
            next_favs.retain(|s| !is_managed_pack_stored(s));
            save_favourites_on(p, &next_favs)?;
            if graphics_dirty {
                let file = p.file(emusen_platform_client::galaxia::consts::FILE_GRAPHICS).map_err(|e| e.to_string())?;
                let name = file.file_name().and_then(|n| n.to_str()).ok_or_else(|| "missing graphics config file name".to_owned())?;
                p.model_save(emusen_platform_client::galaxia::consts::MODEL_GRAPHICS_CONFIG, None, name, graphics_doc)
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    /// Deletes only `DIR_SHADERS/pack/` and clears dangling `slang:pack/...` references synchronously for tests.
    pub fn remove_pack(&mut self, view: &mut SettingsView, platform_library: &str) -> Result<(), String> {
        let loaded = (!platform_library.is_empty()).then(|| emusen_platform_client::Platform::load(platform_library)).transpose().map_err(|e| e.to_string())?;
        let mut next_view = view.clone();
        let mut next_board = self.clone();
        let dirty = next_board.finish_remove_pack(&mut next_view);
        Self::persist_remove_pack(
            loaded.as_deref(),
            self.pack_dir.clone(),
            self.favourites_loaded,
            &next_board.favourites,
            &self.pending_fav_deltas,
            dirty,
            &next_view.read.graphics,
        )?;
        self.finish_remove_pack(view);
        Ok(())
    }
}

pub(super) fn stored_lever_value(graphics: &Value, console: &str, stored: &str, lever: &Lever) -> f64 {
    let held = &graphics["ShaderParameters"][console][stored][&lever.id];
    text_of(held).trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite()).unwrap_or(lever.own)
}

pub(super) fn order_crt_levers(mut list: Vec<Lever>) -> Vec<Lever> {
    let mut head = Vec::with_capacity(list.len());
    for id in CRT_BOARD_ORDER {
        if let Some(pos) = list.iter().position(|l| l.id == id) {
            head.push(list.remove(pos));
        }
    }
    head.extend(list);
    head
}

pub(super) fn levers_from_builtin(filter: &Value, console: &str) -> Vec<Lever> {
    let defaults = &filter["defaults"];
    filter["settings"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| {
            let id = text_of(&s["id"]);
            let own = [console, ""].iter().find_map(|c| defaults[*c][&id].as_u64()).map_or_else(|| bits(&s["initial"]), |b| bits(&json!(b)));
            Lever {
                label: text_of(&s["description"]),
                own,
                range: SliderRange { minimum: bits(&s["minimum"]), maximum: bits(&s["maximum"]), step: bits(&s["step"]) },
                choices: s["choices"].as_array().map(|c| c.iter().map(text_of).collect()).unwrap_or_default(),
                heading: false,
                id,
            }
        })
        .collect()
}

pub(super) fn levers_from_json(raw: &[Value]) -> Vec<Lever> {
    raw.iter()
        .map(|p| {
            let (minimum, maximum) = (bits(&p["minimum"]), bits(&p["maximum"]));
            let description = text_of(&p["description"]);
            let label = if description.trim().is_empty() { text_of(&p["id"]) } else { description.trim().to_owned() };
            Lever {
                id: text_of(&p["id"]),
                label,
                own: bits(&p["initial"]),
                range: SliderRange { minimum, maximum, step: bits(&p["step"]) },
                choices: Vec::new(),
                heading: maximum <= minimum,
            }
        })
        .collect()
}

pub(super) fn clear_managed_pack_graphics(graphics: &mut Value) -> bool {
    let mut dirty = false;
    if let Some(consoles) = graphics.get_mut("Consoles").and_then(Value::as_object_mut) {
        for c_val in consoles.values_mut() {
            if c_val.get("ScreenFilter").and_then(Value::as_str).is_some_and(is_managed_pack_stored) {
                c_val["ScreenFilter"] = json!("None");
                dirty = true;
            }
        }
    }
    if let Some(recent) = graphics.get_mut("RecentShaders").and_then(Value::as_object_mut) {
        for arr_val in recent.values_mut() {
            if let Some(arr) = arr_val.as_array_mut() {
                let before = arr.len();
                arr.retain(|v| !v.as_str().is_some_and(is_managed_pack_stored));
                if arr.len() != before {
                    dirty = true;
                }
            }
        }
    }
    if let Some(params) = graphics.get_mut("ShaderParameters").and_then(Value::as_object_mut) {
        params.retain(|_, c_val| {
            let Some(obj) = c_val.as_object_mut() else { return true };
            let before = obj.len();
            obj.retain(|k, _| !is_managed_pack_stored(k));
            if obj.len() != before {
                dirty = true;
            }
            !obj.is_empty()
        });
    }
    if graphics.get("ShaderParameters").and_then(Value::as_object).is_some_and(Map::is_empty) {
        graphics.as_object_mut().map(|g| g.remove("ShaderParameters"));
    }
    dirty
}

pub(super) fn read_pack_passes_on(p: &emusen_platform_client::Platform, pack_rel: &str) -> Option<usize> {
    if !is_safe_pack_rel(pack_rel) {
        return None;
    }
    let root = p.directory(emusen_platform_client::galaxia::consts::DIR_SHADERS).ok().flatten()?;
    let preset = emusen_platform_client::serenity::preset_load(p, &root.join(pack_rel).to_string_lossy()).ok()?;
    preset["passes"].as_array().map(Vec::len)
}

pub(super) fn read_pack_meta_on(p: &emusen_platform_client::Platform, pack_rel: &str) -> PresetMeta {
    if !is_safe_pack_rel(pack_rel) {
        return PresetMeta { error: Some("Could not read preset".to_owned()), ..Default::default() };
    }
    let Ok(Some(root)) = p.directory(emusen_platform_client::galaxia::consts::DIR_SHADERS) else {
        return PresetMeta::default();
    };
    let Ok(preset) = emusen_platform_client::serenity::preset_load(p, &root.join(pack_rel).to_string_lossy()) else {
        return PresetMeta { error: Some("Could not read preset".to_owned()), ..Default::default() };
    };
    if let Some(msg) = preset.get("message").and_then(Value::as_str).filter(|_| preset.get("fail").is_some()) {
        return PresetMeta { error: Some(msg.to_owned()), ..Default::default() };
    }
    let passes = preset["passes"].as_array().map(Vec::len);
    let mut sources = Vec::new();
    for pass in preset["passes"].as_array().into_iter().flatten() {
        if let Ok(source) = emusen_platform_client::serenity::source_load(p, &text_of(&pass["shader"])) {
            if source.get("fail").is_none() {
                sources.push(source["parameters"].clone());
            }
        }
    }
    let merged = emusen_platform_client::serenity::parameters_merge(p, &json!({ "sources": sources, "overrides": preset["parameters"] })).unwrap_or(Value::Null);
    let levers = merged.as_array().map(|a| levers_from_json(a)).unwrap_or_default();
    PresetMeta { passes, levers, error: None }
}

pub(super) fn read_meta_for(view: &SettingsView, p: &emusen_platform_client::Platform, stored: &str) -> Option<PresetMeta> {
    let pack_rel = pack_preset(stored)?;
    if let Some(Ok(raw_params)) = view.read.levers.get(stored) {
        let passes = read_pack_passes_on(p, pack_rel);
        return Some(PresetMeta { passes, levers: levers_from_json(raw_params), error: None });
    }
    Some(read_pack_meta_on(p, pack_rel))
}

pub(super) fn favourites_file_on(p: &emusen_platform_client::Platform) -> Option<std::path::PathBuf> {
    let graphics = p.file(emusen_platform_client::galaxia::consts::FILE_GRAPHICS).ok()?;
    Some(graphics.parent()?.join("shader_favourites.json"))
}

pub(super) fn merge_fav_deltas(mut merged: Vec<String>, deltas: std::collections::BTreeMap<String, bool>) -> Vec<String> {
    for (stored, want) in deltas {
        if want {
            if !merged.iter().any(|f| f == &stored) {
                merged.push(stored);
            }
        } else {
            merged.retain(|f| f != &stored);
        }
    }
    merged
}

pub fn load_favourites_on(p: &emusen_platform_client::Platform) -> Vec<String> {
    let Some(path) = favourites_file_on(p) else { return Vec::new() };
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    serde_json::from_str::<Value>(&text)
        .ok()
        .and_then(|v| v["favourites"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()))
        .unwrap_or_default()
}

pub fn save_favourites_on(p: &emusen_platform_client::Platform, favourites: &[String]) -> Result<(), String> {
    let Some(path) = favourites_file_on(p) else {
        return Err("Could not locate shader favourites file".to_owned());
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    let body = serde_json::to_string_pretty(&json!({ "favourites": favourites })).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, body).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

pub fn scan_pack_dir_on(p: &emusen_platform_client::Platform) -> (Option<std::path::PathBuf>, u64, String) {
    let Ok(Some(root)) = p.directory(emusen_platform_client::galaxia::consts::DIR_SHADERS) else { return (None, 0, String::new()) };
    let pack_root = root.join(PACK_SUBDIR);
    let mut bytes = 0u64;
    let mut newest = 0i64;
    if pack_root.is_dir() {
        walk_pack(&pack_root, &mut bytes, &mut newest);
    }
    let date = format_day_month(newest);
    (Some(pack_root), bytes, date)
}

pub(super) fn walk_pack(dir: &std::path::Path, bytes: &mut u64, newest: &mut i64) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.filter_map(Result::ok) {
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            walk_pack(&entry.path(), bytes, newest);
        } else if ft.is_file() {
            let Ok(meta) = std::fs::symlink_metadata(entry.path()) else { continue };
            if !meta.file_type().is_file() {
                continue;
            }
            *bytes = bytes.saturating_add(meta.len());
            if let Ok(m) = meta.modified() {
                let secs = m.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
                *newest = (*newest).max(secs);
            }
        }
    }
}

pub(super) fn format_day_month(secs: i64) -> String {
    if secs <= 0 {
        return String::new();
    }
    let iso = crate::words::utc(secs);
    let month = iso.get(5..7).and_then(|s| s.parse::<usize>().ok()).and_then(|m| MONTHS.get(m.saturating_sub(1))).copied();
    let day = iso.get(8..10).and_then(|s| s.parse::<u32>().ok());
    match (day, month) {
        (Some(d), Some(m)) => format!("{d} {m}"),
        _ => String::new(),
    }
}

pub(crate) fn format_bytes(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{} MB", (bytes + 524_288) / 1_048_576)
    } else if bytes >= 1024 {
        format!("{} KB", (bytes + 512) / 1024)
    } else {
        format!("{bytes} B")
    }
}

