use super::*;
use super::pack_fs::{merge_fav_deltas, read_meta_for};

/// The eight Eclipse #20 category filters in board order (`EclipseShaders.dc.html:113`).
pub const SHADER_CATEGORIES: [(&str, &str); 8] = [
    ("favourites", "Favourites"),
    ("crt", "CRT"),
    ("handheld", "Handheld panels"),
    ("broadcast", "Broadcast and composite"),
    ("scaling", "Sharpening and scaling"),
    ("colour", "Colour and film"),
    ("bezel", "Borders and bezels"),
    ("console", "Made for one console"),
];

/// Folder filter pills for `.slangp` presets in Tool 9 Shaders.
pub const SHADER_FOLDERS: [(&str, &str); 7] = [
    ("all", "All Folders"),
    ("crt/", "crt/"),
    ("handheld/", "handheld/"),
    ("ntsc/", "ntsc/"),
    ("scalers/", "scalers/"),
    ("deblur/", "deblur/"),
    ("bezel/", "bezel/"),
];

/// The last source tab's index: All, Recent, EmuSen's, libretro, Favorites.
pub const LAST_SOURCE: usize = 4;
/// The focus zone of the folder pills, between the source tabs and the search box.
pub const ZONE_FOLDERS: usize = 12;
pub const FOLDER_ACTION_BASE: usize = 200;
pub const ACTION_OPEN_ALL_PARAMS: usize = 1000;
pub const ACTION_APPLY_ALL_TV: usize = 1001;
pub const ACTION_APPLY_ALL_HANDHELD: usize = 1002;
pub const ACTION_RESET_CONSOLE_DEFAULT: usize = 1003;


#[derive(Clone, Debug, Default)]
pub struct PresetMeta {
    pub passes: Option<usize>,
    pub levers: Vec<Lever>,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct ShaderItem {
    pub stored: String,
    pub name: String,
    pub category: usize,
    pub passes: Option<usize>,
    pub settings_count: usize,
    pub builtin_key: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PackTransfer {
    pub downloading: bool,
    pub extracting: bool,
    pub progress_pct: f64,
    pub progress_words: String,
    pub error_words: String,
}

impl PackTransfer {
    pub fn is_busy(&self) -> bool {
        self.downloading || self.extracting
    }
}

#[derive(Clone, Debug)]
pub enum ShadersOutcome {
    None,
    Changed,
    Saved(Outcome),
    Search { title: String, prompt: String, start: String },
    SearchParams { title: String, prompt: String, start: String },
    OpenSettingsPage { console: String, stored: String, return_row: usize },
    OpenFolder,
    RemoveConfirmed,
    StartPackDownload,
    CancelPackTransfer,
}

/// Background-collected shader pack scan, favourites, and preset metadata for `ShadersBoard`.
#[derive(Clone, Debug, Default)]
pub struct ShadersOpenData {
    pub favourites: Option<Vec<String>>,
    pub pack_dir: Option<std::path::PathBuf>,
    pub pack_bytes: u64,
    pub pack_date: String,
    pub pack_transfer: PackTransfer,
    pub meta_cache: std::collections::BTreeMap<String, PresetMeta>,
}

/// Decoupled `ShadersEclipse.qml` payload splitting virtualized arrays from fast focus/scrub scalars.
#[derive(Clone, Debug)]
pub struct ShadersParts {
    pub presets_json: String,
    pub categories_json: String,
    pub sliders_json: String,
    pub meta: Value,
    pub board: Value,
}


/// Interactive state for Eclipse board #20 (`ShadersEclipse.qml`).
#[derive(Clone, Debug)]
pub struct ShadersBoard {
    pub return_row: usize,
    pub return_params: bool,
    pub source: usize,
    pub category: usize,
    pub folder: usize,
    pub scope: usize,
    pub console_index: usize,
    pub consoles: Vec<(String, String)>,
    pub tv_consoles: std::collections::BTreeSet<String>,
    pub focus_zone: usize,
    pub focused_preset: usize,
    pub focused_slider: usize,
    pub pack_btn: usize,
    pub param_btn: usize,
    pub search: String,
    pub param_search: String,
    pub split: f64,
    pub comparing: bool,
    pub confirm_remove: bool,
    pub favourites: Vec<String>,
    pub favourites_loaded: bool,
    pub pending_fav_deltas: std::collections::BTreeMap<String, bool>,
    pub pack_dir: Option<std::path::PathBuf>,
    pub pack_bytes: u64,
    pub pack_date: String,
    pub pack_transfer: PackTransfer,
    pub meta_cache: std::collections::BTreeMap<String, PresetMeta>,
    pub preview_stored: Option<String>,
}


impl ShadersBoard {
    /// Zero-I/O in-memory initialization so `#20 Shaders` opens immediately on the GUI thread.
    pub fn open_immediate(view: &SettingsView, return_row: usize) -> Self {
        let tv_consoles: std::collections::BTreeSet<String> = view.consoles("televisions").into_iter().collect();
        let all = view.consoles("every");
        let mut consoles: Vec<(String, String)> = Vec::with_capacity(all.len());
        for c in all.iter().filter(|c| tv_consoles.contains(*c)) {
            consoles.push((c.clone(), view.console_name(c)));
        }
        for c in all.iter().filter(|c| !tv_consoles.contains(*c)) {
            consoles.push((c.clone(), view.console_name(c)));
        }
        let running = view.facts["system"].as_str().filter(|s| !s.is_empty());
        let console_index = running
            .and_then(|r| consoles.iter().position(|(c, _)| c == r))
            .or_else(|| {
                let systems = view.facts["systems"].as_object()?;
                consoles.iter().position(|(c, _)| systems.get(c).and_then(Value::as_u64).unwrap_or(0) > 0)
            })
            .or_else(|| consoles.iter().position(|(c, _)| c == "SNES"))
            .unwrap_or(0);
        let active = consoles
            .get(console_index)
            .map(|(c, _)| view.shader_of(c))
            .unwrap_or_default();
        let active_is_tv = consoles.get(console_index).is_some_and(|(c, _)| tv_consoles.contains(c));
        let source = usize::from(pack_preset(&active).is_some());
        let category = default_category(view, source, &active, active_is_tv);
        let mut board = ShadersBoard {
            return_row,
            return_params: false,
            source,
            category,
            folder: 0,
            scope: 1,
            console_index,
            consoles,
            tv_consoles,
            focus_zone: 4,
            focused_preset: 0,
            focused_slider: 0,
            pack_btn: 0,
            param_btn: 0,
            search: String::new(),
            param_search: String::new(),
            split: 0.5,
            comparing: false,
            confirm_remove: false,
            favourites: Vec::new(),
            favourites_loaded: false,
            pending_fav_deltas: std::collections::BTreeMap::new(),
            pack_dir: None,
            pack_bytes: 0,
            pack_date: String::new(),
            pack_transfer: PackTransfer::default(),
            meta_cache: std::collections::BTreeMap::new(),
            preview_stored: None,
        };
        let list = board.visible_items(view);
        if let Some(pos) = list.iter().position(|i| i.stored == active) {
            board.focused_preset = pos;
        }
        board.sync_preview_stored_in_memory(view);
        board
    }

    /// Reads favourites, `DIR_SHADERS/pack/` disk info, and visible preset metadata on a worker thread.
    pub fn collect_open_data(
        platform: Option<&emusen_platform_client::Platform>,
        view: &SettingsView,
        board: &ShadersBoard,
        include_scan: bool,
    ) -> ShadersOpenData {
        let mut data = ShadersOpenData::default();
        let Some(p) = platform else { return data };
        if include_scan {
            data.favourites = Some(load_favourites_on(p));
            let (dir, bytes, date) = scan_pack_dir_on(p);
            data.pack_dir = dir;
            data.pack_bytes = bytes;
            data.pack_date = date;
        }
        let items = board.visible_items(view);
        for item in items.iter().take(24) {
            if item.builtin_key.is_none() && !board.meta_cache.contains_key(&item.stored) {
                if let Some(meta) = read_meta_for(view, p, &item.stored) {
                    data.meta_cache.insert(item.stored.clone(), meta);
                }
            }
        }
        if let Some(target) = items.get(board.focused_preset) {
            if target.builtin_key.is_none() && !board.meta_cache.contains_key(&target.stored) && !data.meta_cache.contains_key(&target.stored) {
                if let Some(meta) = read_meta_for(view, p, &target.stored) {
                    data.meta_cache.insert(target.stored.clone(), meta);
                }
            }
        }
        data
    }

    /// Merges background-loaded pack scan and preset metadata into `self`; returns updated favourites when pending deltas merged.
    pub fn apply_open_data(&mut self, data: ShadersOpenData, view: &SettingsView) -> Option<Vec<String>> {
        let mut persist = None;
        if let Some(favs) = data.favourites {
            self.favourites_loaded = true;
            let deltas = std::mem::take(&mut self.pending_fav_deltas);
            let had_deltas = !deltas.is_empty();
            self.favourites = merge_fav_deltas(favs, deltas);
            if had_deltas {
                persist = Some(self.favourites.clone());
            }
        }
        if data.pack_dir.is_some() {
            self.pack_dir = data.pack_dir;
            self.pack_bytes = data.pack_bytes;
            self.pack_date = data.pack_date;
        }
        self.meta_cache.extend(data.meta_cache);
        self.sync_preview_stored_in_memory(view);
        persist
    }

    /// Opens `#20 Shaders` synchronously (loading `Platform` once) for direct model tests.
    pub fn open(view: &SettingsView, platform_library: &str, return_row: usize) -> Self {
        let mut board = Self::open_immediate(view, return_row);
        if !platform_library.is_empty() {
            if let Ok(p) = emusen_platform_client::Platform::load(platform_library) {
                let data = Self::collect_open_data(Some(&p), view, &board, true);
                let _ = board.apply_open_data(data, view);
                return board;
            }
        }
        board.favourites_loaded = true;
        board.sync_preview_stored_in_memory(view);
        board
    }

    pub fn active_console(&self) -> Option<&str> {
        self.consoles.get(self.console_index).map(|(c, _)| c.as_str())
    }

    pub fn active_console_name(&self) -> &str {
        self.consoles.get(self.console_index).map_or("Super Nintendo", |(_, n)| n.as_str())
    }

    pub fn set_console_in_memory(&mut self, view: &SettingsView, index: usize) -> bool {
        if self.consoles.is_empty() {
            return false;
        }
        let next = index.min(self.consoles.len() - 1);
        self.console_index = next;
        self.scope = 1;
        let active = self.consoles.get(next).map(|(c, _)| view.shader_of(c)).unwrap_or_default();
        if self.source == 0 && self.visible_items(view).is_empty() {
            let is_tv = self.consoles.get(next).is_some_and(|(c, _)| self.tv_consoles.contains(c));
            self.category = default_category(view, self.source, &active, is_tv);
            if self.visible_items(view).is_empty() {
                let counts = self.category_counts(view);
                if let Some(cat) = (1..SHADER_CATEGORIES.len()).find(|&c| counts[c] > 0) {
                    self.category = cat;
                }
            }
        }
        let items = self.visible_items(view);
        if let Some(pos) = items.iter().position(|i| i.stored == active) {
            self.focused_preset = pos;
        } else {
            self.focused_preset = 0;
        }
        self.focused_slider = 0;
        self.sync_preview_stored_in_memory(view);
        true
    }

    pub(super) fn builtin_items(&self, view: &SettingsView) -> Vec<ShaderItem> {
        let console = if self.scope == 1 { self.active_console() } else { None };
        let filters = view.read.catalogue["filters"].as_array().map(Vec::as_slice).unwrap_or_default();
        filters
            .iter()
            .filter(|f| {
                let key = text_of(&f["key"]);
                if key.starts_with("effect.") && key.ends_with(".linear") {
                    return false;
                }
                console.is_none_or(|c| f["consoles"].as_array().is_none_or(|list| list.iter().any(|x| x == c)))
            })
            .map(|f| {
                let key = text_of(&f["key"]);
                let stored = text_of(&f["name"]);
                let passes = f["passes"].as_array().map(Vec::len);
                let settings_count = f["settings"].as_array().map_or(0, Vec::len);
                ShaderItem {
                    category: categorize_builtin(&key, f["consoles"].as_array().is_some()),
                    name: stored.clone(),
                    stored,
                    passes: passes.filter(|&p| p > 0 || !f["built"].as_bool().unwrap_or(false)),
                    settings_count,
                    builtin_key: Some(key),
                }
            })
            .collect()
    }

    pub(super) fn pack_items(&self, view: &SettingsView) -> Vec<ShaderItem> {
        view.read
            .pack
            .iter()
            .map(|path| {
                let stored = format!("{PACK_PREFIX}{path}");
                let cached = self.meta_cache.get(&stored);
                ShaderItem {
                    name: SettingsView::shader_name(&stored),
                    category: categorize_pack(path),
                    passes: cached.and_then(|m| m.passes),
                    settings_count: cached.map_or(0, |m| m.levers.len()),
                    stored,
                    builtin_key: None,
                }
            })
            .collect()
    }

    pub(super) fn recent_items(&self, view: &SettingsView) -> Vec<ShaderItem> {
        let console = self.current_console();
        let all_by_stored: std::collections::HashMap<String, ShaderItem> = self
            .builtin_items(view)
            .into_iter()
            .chain(self.pack_items(view))
            .map(|item| (item.stored.clone(), item))
            .collect();
        view.read.graphics["RecentShaders"][console]
            .as_array()
            .into_iter()
            .flatten()
            .map(text_of)
            .filter_map(|stored| all_by_stored.get(&stored).cloned())
            .collect()
    }

    pub fn source_items(&self, view: &SettingsView, source: usize) -> Vec<ShaderItem> {
        match source {
            0 => self.builtin_items(view),
            1 => self.pack_items(view),
            2 => {
                let mut out = self.builtin_items(view);
                out.extend(self.pack_items(view));
                out
            }
            3 => self.recent_items(view),
            4 => self
                .builtin_items(view)
                .into_iter()
                .chain(self.pack_items(view))
                .filter(|item| self.is_favourite(&item.stored))
                .collect(),
            _ => self.builtin_items(view),
        }
    }

    pub fn category_counts(&self, view: &SettingsView) -> [usize; 8] {
        let items = self.source_items(view, self.source);
        let mut counts = [0usize; 8];
        for item in &items {
            if self.is_favourite(&item.stored) {
                counts[0] += 1;
            }
            if item.category < 8 {
                counts[item.category] += 1;
            }
        }
        counts
    }

    pub fn is_favourite(&self, stored: &str) -> bool {
        self.favourites.iter().any(|f| f == stored)
    }

    pub(super) fn matches_folder(&self, item: &ShaderItem) -> bool {
        if self.folder == 0 || self.folder >= SHADER_FOLDERS.len() {
            return true;
        }
        let target = SHADER_FOLDERS[self.folder].0;
        if let Some(rel) = pack_preset(&item.stored) {
            let norm = rel.strip_prefix("pack/").unwrap_or(rel).to_ascii_lowercase();
            return match target {
                "crt/" => norm.starts_with("crt/") || norm.contains("/crt"),
                "handheld/" => norm.starts_with("handheld/") || norm.contains("lcd") || norm.contains("dotmatrix"),
                "ntsc/" => norm.starts_with("ntsc/") || norm.contains("ntsc") || norm.contains("blargg"),
                "scalers/" => norm.starts_with("scalers/") || norm.contains("interpolation") || norm.contains("xbr") || norm.contains("scalefx"),
                "deblur/" => norm.starts_with("deblur/") || norm.contains("deblur") || norm.contains("sharpen"),
                "bezel/" => norm.starts_with("bezel/") || norm.contains("bezel") || norm.contains("border"),
                _ => true,
            };
        }
        match target {
            "crt/" => item.category == 1,
            "handheld/" => item.category == 2,
            "ntsc/" => item.category == 3,
            "scalers/" => item.category == 4,
            "bezel/" => item.category == 6,
            _ => false,
        }
    }

    pub fn visible_items(&self, view: &SettingsView) -> Vec<ShaderItem> {
        let q = self.search.trim().to_ascii_lowercase();
        let use_category = self.source <= 1 && self.folder == 0;
        self.source_items(view, self.source)
            .into_iter()
            .filter(|item| {
                let in_cat = if !use_category {
                    true
                } else if self.category == 0 {
                    self.is_favourite(&item.stored)
                } else {
                    item.category == self.category
                };
                in_cat
                    && self.matches_folder(item)
                    && (q.is_empty() || item.name.to_ascii_lowercase().contains(&q) || item.stored.to_ascii_lowercase().contains(&q))
            })
            .collect()
    }

    pub fn focused_item(&self, view: &SettingsView) -> Option<ShaderItem> {
        let list = self.visible_items(view);
        list.get(self.focused_preset.min(list.len().saturating_sub(1))).cloned()
    }

    /// Updates focus and `preview_stored` strictly from in-memory/cached metadata without disk I/O.
    pub fn sync_preview_stored_in_memory(&mut self, view: &SettingsView) {
        let items = self.visible_items(view);
        if items.is_empty() {
            self.focused_preset = 0;
            self.preview_stored = None;
            return;
        }
        self.focused_preset = self.focused_preset.min(items.len() - 1);
        let target = &items[self.focused_preset];
        self.preview_stored = Some(target.stored.clone());
        let slider_len = self.sliders_in_memory(view).len();
        self.focused_slider = if slider_len == 0 { 0 } else { self.focused_slider.min(slider_len - 1) };
    }

    /// True if any visible pack preset or focused preset lacks cached metadata.
    pub fn needs_visible_meta(&self, view: &SettingsView) -> bool {
        let items = self.visible_items(view);
        items.iter().take(24).any(|i| i.builtin_key.is_none() && !self.meta_cache.contains_key(&i.stored))
            || items.get(self.focused_preset).is_some_and(|i| i.builtin_key.is_none() && !self.meta_cache.contains_key(&i.stored))
    }

    pub fn sync_preview_stored(&mut self, view: &SettingsView, platform_library: &str) {
        let items = self.visible_items(view);
        if items.is_empty() {
            self.focused_preset = 0;
            self.preview_stored = None;
            return;
        }
        self.focused_preset = self.focused_preset.min(items.len() - 1);
        if !platform_library.is_empty() {
            if let Ok(p) = emusen_platform_client::Platform::load(platform_library) {
                for item in items.iter().take(24) {
                    if item.builtin_key.is_none() {
                        self.ensure_meta_on(view, Some(&p), platform_library, &item.stored);
                    }
                }
                if let Some(target) = items.get(self.focused_preset) {
                    if target.builtin_key.is_none() {
                        self.ensure_meta_on(view, Some(&p), platform_library, &target.stored);
                    }
                }
            }
        }
        self.sync_preview_stored_in_memory(view);
    }

    pub fn ensure_meta_on(&mut self, view: &SettingsView, platform: Option<&emusen_platform_client::Platform>, platform_library: &str, stored: &str) {
        if self.meta_cache.contains_key(stored) {
            return;
        }
        let Some(pack_rel) = pack_preset(stored) else { return };
        let loaded;
        let p = match platform {
            Some(p) => p,
            None if !platform_library.is_empty() => {
                let Ok(p) = emusen_platform_client::Platform::load(platform_library) else { return };
                loaded = p;
                &loaded
            }
            None => return,
        };
        if let Some(meta) = read_meta_for(view, p, stored) {
            let _ = pack_rel;
            self.meta_cache.insert(stored.to_owned(), meta);
        }
    }

    pub fn ensure_meta(&mut self, view: &SettingsView, platform_library: &str, stored: &str) {
        self.ensure_meta_on(view, None, platform_library, stored);
    }

    pub(super) fn levers_in_memory(&self, view: &SettingsView, stored: &str, console: &str) -> (Option<usize>, Vec<Lever>) {
        if pack_preset(stored).is_some() {
            if let Some(m) = self.meta_cache.get(stored) {
                return (m.passes, m.levers.clone());
            }
            if let Some(Ok(raw_params)) = view.read.levers.get(stored) {
                return (None, levers_from_json(raw_params));
            }
            return (None, Vec::new());
        }
        let Some(filter) = view.builtin(console, stored) else {
            let any_console = view.read.catalogue["filters"].as_array().and_then(|fs| fs.iter().find(|f| f["name"] == stored || f["key"] == stored));
            let Some(f) = any_console else { return (None, Vec::new()) };
            return (f["passes"].as_array().map(Vec::len).filter(|&p| p > 0), levers_from_builtin(f, console));
        };
        let passes = filter["passes"].as_array().map(Vec::len).filter(|&p| p > 0 || !filter["built"].as_bool().unwrap_or(false));
        let mut list = levers_from_builtin(filter, console);
        if stored == "CRT" {
            list = order_crt_levers(list);
        }
        (passes, list)
    }

    pub(super) fn levers_for(&mut self, view: &SettingsView, platform_library: &str, stored: &str, console: &str) -> (Option<usize>, Vec<Lever>) {
        if pack_preset(stored).is_some() {
            self.ensure_meta(view, platform_library, stored);
        }
        self.levers_in_memory(view, stored, console)
    }

    pub(super) fn current_console(&self) -> &str {
        self.active_console().unwrap_or("SNES")
    }

    pub(super) fn current_stored(&self, view: &SettingsView) -> String {
        self.preview_stored.clone().unwrap_or_else(|| view.shader_of(self.current_console()))
    }

    pub(super) fn stored_value(&self, view: &SettingsView, console: &str, stored: &str, lever: &Lever) -> f64 {
        stored_lever_value(&view.read.graphics, console, stored, lever)
    }

    pub(super) fn sliders_from_levers(&self, view: &SettingsView, console: &str, stored: &str, levers: Vec<Lever>) -> Vec<(Lever, f64)> {
        let query = self.param_search.trim().to_lowercase();
        levers
            .into_iter()
            .filter(|l| !l.heading && (!l.choices.is_empty() || is_bool_param(l) || l.range.maximum > l.range.minimum))
            .filter(|l| query.is_empty() || l.label.to_lowercase().contains(&query) || l.id.to_lowercase().contains(&query))
            .map(|l| {
                let v = self.stored_value(view, console, stored, &l);
                (l, v)
            })
            .collect()
    }

    /// Returns all visible preset parameters (sliders, toggles, choices) using cached/in-memory metadata.
    pub fn sliders_in_memory(&self, view: &SettingsView) -> Vec<(Lever, f64)> {
        let stored = self.current_stored(view);
        let console = self.current_console().to_owned();
        let (_, levers) = self.levers_in_memory(view, &stored, &console);
        self.sliders_from_levers(view, &console, &stored, levers)
    }

    pub fn sliders(&mut self, view: &SettingsView, platform_library: &str) -> Vec<(Lever, f64)> {
        let stored = self.current_stored(view);
        let console = self.current_console().to_owned();
        let (_, levers) = self.levers_for(view, platform_library, &stored, &console);
        self.sliders_from_levers(view, &console, &stored, levers)
    }

    pub fn preview_target_in_memory(&self, view: &SettingsView) -> crate::shader_preview::PreviewTarget {
        let stored = self.current_stored(view);
        let console = self.current_console().to_owned();
        let (_, levers) = self.levers_in_memory(view, &stored, &console);
        let mut values = std::collections::BTreeMap::new();
        for l in &levers {
            if !l.heading {
                values.insert(l.id.clone(), self.stored_value(view, &console, &stored, l) as f32);
            }
        }
        crate::shader_preview::PreviewTarget { stored, console: (self.scope == 1).then_some(console), values }
    }

    pub fn preview_target(&mut self, view: &SettingsView, platform_library: &str) -> crate::shader_preview::PreviewTarget {
        let stored = self.current_stored(view);
        let console = self.current_console().to_owned();
        let (_, levers) = self.levers_for(view, platform_library, &stored, &console);
        let mut values = std::collections::BTreeMap::new();
        for l in &levers {
            if !l.heading {
                values.insert(l.id.clone(), self.stored_value(view, &console, &stored, l) as f32);
            }
        }
        crate::shader_preview::PreviewTarget { stored, console: (self.scope == 1).then_some(console), values }
    }
}

pub(super) fn default_category(view: &SettingsView, source: usize, active: &str, is_tv: bool) -> usize {
    if source == 1 {
        return pack_preset(active).map_or(1, categorize_pack);
    }
    if let Some(f) = view.read.catalogue["filters"].as_array().and_then(|fs| fs.iter().find(|f| f["name"] == active || f["key"] == active)) {
        let key = text_of(&f["key"]);
        let cat = categorize_builtin(&key, f["consoles"].as_array().is_some());
        if active != "None" && key != crate::display::PLAIN {
            return cat;
        }
    }
    if is_tv { 1 } else { 2 }
}

pub(super) fn categorize_builtin(key: &str, console_limited: bool) -> usize {
    if key == "CRT" || key == "CRT (Lottes)" || key.contains("Crt") || key.contains("Scanlines") {
        1
    } else if console_limited || key.contains("LCD") {
        2
    } else {
        4
    }
}

pub(super) fn categorize_pack(path: &str) -> usize {
    let p = path.to_ascii_lowercase();
    let has = |terms: &[&str]| terms.iter().any(|t| p.contains(t));
    if has(&["bezel", "border", "mega_bezel"]) {
        6
    } else if has(&["handheld", "lcd", "dotmatrix", "gameboy", "gba"]) {
        2
    } else if has(&["ntsc", "pal", "vhs", "blargg", "composite", "svideo", "s-video", "broadcast"]) {
        3
    } else if has(&["interpolation", "pixel-art-scaling", "scalefx", "xbr", "nnedi", "anti-aliasing", "sharpen", "fsr", "omniscale", "sabr", "eagle", "hqx"]) {
        4
    } else if has(&["film", "color", "colour", "misc", "deband", "dither", "cel"]) {
        5
    } else if p.starts_with("crt/") || p.contains("/crt") || p.contains("crt") {
        1
    } else if has(&["presets/", "snes/", "nes/", "psx/", "n64/", "genesis/", "megadrive/", "saturn/", "dc/", "psp/", "nds/"]) {
        7
    } else {
        5
    }
}
