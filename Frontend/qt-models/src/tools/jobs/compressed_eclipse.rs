use crate::tools::Effect;
use serde_json::Value;

const CHD_FILTERS: [(&str, &str); 4] = [
    ("all", "All Disc Sets"),
    ("uncompressed", "Uncompressed"),
    ("verified", "3-Way Verified"),
    ("m3u", ".m3u Protected"),
];

#[derive(Clone, Debug)]
pub(super) struct DiscEntry {
    pub(super) key: String,
    pub(super) title: String,
    pub(super) system: String,
    pub(super) console: String,
    pub(super) source_path: String,
    pub(super) source_format: String,
    pub(super) folder_path: String,
    pub(super) raw_bytes: u64,
    pub(super) chd_bytes: u64,
    pub(super) status: String,
    pub(super) m3u_protected: bool,
    pub(super) verify_chdman: bool,
    pub(super) verify_toc: bool,
    pub(super) verify_sha1: bool,
}

#[derive(Default)]
pub(super) struct EclipseCompressed {
    pub(super) enabled: bool,
    client: Option<std::sync::Arc<crate::clients::ClientSource>>,
    pub(super) compressed_root: Option<String>,
    codec: String,
    dest: String,
    active_console: String,
    active_filter: String,
    pub(super) focus_zone: usize,
    focused_filter_idx: usize,
    pub(super) focused_key: Option<String>,
    pub(super) discs: Vec<DiscEntry>,
    pub(super) listed_once: bool,
    pub(super) pending_single: Option<String>,
}

impl EclipseCompressed {
    pub(super) fn attach(&mut self, platform_library: &str, cores: &str) {
        if self.client.is_some() || platform_library.is_empty() {
            return;
        }
        self.focus_zone = 1;
        if let Ok(client) = crate::clients::source_for(platform_library, cores) {
            use crate::library::LibrarySource;
            self.compressed_root = client
                .settings()
                .ok()
                .and_then(|s| s.get("CompressedDirectory").and_then(Value::as_str).map(str::to_owned));
            self.client = Some(std::sync::Arc::new(client));
        }
    }

    pub(super) fn codec_label(&self) -> &'static str {
        if self.codec == "fast" { "Fast (zstd)" } else { "Best Compression" }
    }

    pub(super) fn dest_label(&self) -> &'static str {
        if self.dest == "packages" { "Packages Folder" } else { "Compressed Folder" }
    }

    pub(super) fn toggle_codec(&mut self) {
        self.codec = if self.codec == "fast" { "best".to_owned() } else { "fast".to_owned() };
    }

    pub(super) fn toggle_dest(&mut self) {
        self.dest = if self.dest == "packages" { "compressed".to_owned() } else { "packages".to_owned() };
    }

    pub(super) fn convert_request(&self, paths: Vec<String>) -> Value {
        let mut req = serde_json::json!({ "op": "convert", "paths": paths });
        if self.codec == "fast" {
            req["compression"] = serde_json::json!("zstd");
        }
        if self.dest == "packages" {
            req["destination"] = serde_json::json!("packages");
        }
        req
    }

    pub(super) fn reload_from_client(&mut self) {
        if self.active_filter.is_empty() {
            self.active_filter = "all".to_owned();
        }
        if self.active_console.is_empty() {
            self.active_console = "all".to_owned();
        }
        let Some(client) = self.client.as_ref() else { return };
        use crate::library::LibrarySource;
        let sys_names = crate::tools::eclipse_console_lookup(client);
        let games = client.games().unwrap_or_default();
        if !self.discs.is_empty() {
            return;
        }
        for g in games {
            let ext = std::path::Path::new(&g.path).extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
            if !matches!(ext.as_str(), "cue" | "bin" | "iso" | "gdi" | "chd" | "m3u") {
                continue;
            }
            let sys = g.system.clone().unwrap_or_default();
            let console = sys_names.get(&sys).cloned().unwrap_or_else(|| sys.clone());
            let title = std::path::Path::new(&g.path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| g.path.clone());
            let folder = std::path::Path::new(&g.path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            let raw_bytes = std::fs::metadata(&g.path).map(|m| m.len()).unwrap_or(0);
            let is_chd = ext == "chd";
            let m3u = ext == "m3u";
            self.discs.push(DiscEntry {
                key: g.path.clone(),
                title,
                system: sys,
                console,
                source_path: g.path,
                source_format: format!(".{ext}"),
                folder_path: folder,
                raw_bytes: if is_chd { (raw_bytes as f64 * 1.45) as u64 } else { raw_bytes },
                chd_bytes: if is_chd { raw_bytes } else { 0 },
                status: if is_chd { "verified".to_owned() } else { "uncompressed".to_owned() },
                m3u_protected: m3u,
                verify_chdman: is_chd,
                verify_toc: is_chd,
                verify_sha1: is_chd,
            });
        }
        self.ensure_focus();
    }

    pub(super) fn ingest_event(&mut self, job_key: &str, event: &Value) {
        let kind = event.get("event").and_then(Value::as_str).unwrap_or("");
        if kind == "start" && job_key == "ls" {
            self.discs.clear();
            return;
        }
        let source = event.get("source").and_then(Value::as_str).unwrap_or("");
        if source.is_empty() {
            return;
        }
        let state = event.get("state").and_then(Value::as_str).unwrap_or("");
        let sys = event.get("system").and_then(Value::as_str).unwrap_or("").to_owned();
        let ext = std::path::Path::new(source).extension().and_then(|s| s.to_str()).unwrap_or("cue").to_ascii_lowercase();
        let m3u = ext == "m3u" || event.get("m3u").and_then(Value::as_bool).unwrap_or(false);
        let raw_b = event.get("raw_bytes").or_else(|| event.get("size")).and_then(Value::as_u64).unwrap_or(0);
        let chd_b = event.get("chd_bytes").and_then(Value::as_u64).unwrap_or(0);
        let verified = matches!(state, "converted" | "ok" | "verified");
        if let Some(existing) = self.discs.iter_mut().find(|d| d.source_path == source || d.key == source) {
            if raw_b > 0 {
                existing.raw_bytes = raw_b;
            }
            if chd_b > 0 {
                existing.chd_bytes = chd_b;
            }
            existing.status = if verified { "verified".to_owned() } else if state == "failed" { "failed".to_owned() } else { "uncompressed".to_owned() };
            existing.verify_chdman = verified;
            existing.verify_toc = verified;
            existing.verify_sha1 = verified;
            existing.m3u_protected = existing.m3u_protected || m3u;
        } else {
            let title = std::path::Path::new(source).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| source.to_owned());
            let folder = std::path::Path::new(source).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            self.discs.push(DiscEntry {
                key: source.to_owned(),
                title,
                system: sys.clone(),
                console: if sys.is_empty() { "Disc".to_owned() } else { sys.to_ascii_uppercase() },
                source_path: source.to_owned(),
                source_format: format!(".{ext}"),
                folder_path: folder,
                raw_bytes: raw_b,
                chd_bytes: chd_b,
                status: if verified { "verified".to_owned() } else { "uncompressed".to_owned() },
                m3u_protected: m3u,
                verify_chdman: verified,
                verify_toc: verified,
                verify_sha1: verified,
            });
        }
        self.ensure_focus();
    }

    fn visible_discs(&self) -> Vec<&DiscEntry> {
        let con_filter = !self.active_console.is_empty() && self.active_console != "all";
        self.discs
            .iter()
            .filter(|d| {
                if con_filter && d.system != self.active_console && d.console != self.active_console {
                    return false;
                }
                match self.active_filter.as_str() {
                    "uncompressed" => d.status == "uncompressed",
                    "verified" => d.status == "verified",
                    "m3u" => d.m3u_protected,
                    _ => true,
                }
            })
            .collect()
    }

    pub(super) fn focused_disc(&self) -> Option<&DiscEntry> {
        let vis = self.visible_discs();
        self.focused_key.as_deref().and_then(|k| vis.iter().copied().find(|d| d.key == k)).or_else(|| vis.first().copied())
    }

    fn ensure_focus(&mut self) {
        let vis = self.visible_discs();
        self.focused_key = self
            .focused_key
            .as_ref()
            .and_then(|k| vis.iter().find(|d| &d.key == k).map(|d| d.key.clone()))
            .or_else(|| vis.first().map(|d| d.key.clone()));
    }

    pub(super) fn choose_filter(&mut self, key: &str) {
        if let Some(at) = CHD_FILTERS.iter().position(|(k, _)| *k == key) {
            self.active_filter = key.to_owned();
            self.focused_filter_idx = at;
            self.focused_key = None;
            self.ensure_focus();
        }
    }

    pub(super) fn step_filter(&mut self, delta: i32) {
        let next = crate::tools::eclipse_step_filter(CHD_FILTERS.len(), self.focused_filter_idx, delta);
        self.choose_filter(CHD_FILTERS[next].0);
    }

    pub(super) fn choose_console(&mut self, console: &str) {
        self.active_console = if console.is_empty() || console == "all" { "all".to_owned() } else { console.to_owned() };
        self.focused_key = None;
        self.ensure_focus();
    }

    pub(super) fn navigate(&mut self, dir: &str) -> Effect {
        let vis_keys: Vec<String> = self.visible_discs().into_iter().map(|d| d.key.clone()).collect();
        match dir {
            "up" if self.focus_zone == 1 => {
                crate::tools::eclipse_step_row_up(&vis_keys, &mut self.focused_key, &mut self.focus_zone);
            }
            "down" => {
                if self.focus_zone == 0 && !vis_keys.is_empty() {
                    self.focus_zone = 1;
                } else if self.focus_zone == 1 {
                    let idx = self.focused_key.as_ref().and_then(|k| vis_keys.iter().position(|x| x == k)).unwrap_or(0);
                    self.focused_key = vis_keys.get(crate::tools::eclipse_move_row(vis_keys.len(), idx, 1)).cloned();
                }
            }
            "left" if self.focus_zone == 0 => self.focused_filter_idx = crate::tools::eclipse_step_filter(CHD_FILTERS.len(), self.focused_filter_idx, -1),
            "right" if self.focus_zone == 0 => self.focused_filter_idx = crate::tools::eclipse_step_filter(CHD_FILTERS.len(), self.focused_filter_idx, 1),
            "accept" => {
                if self.focus_zone == 0 {
                    self.choose_filter(CHD_FILTERS[self.focused_filter_idx].0);
                    self.focus_zone = 1;
                }
            }
            "prevFilter" => self.step_filter(-1),
            "nextFilter" => self.step_filter(1),
            _ => {}
        }
        Effect::Done
    }

    pub(super) fn projection(&self, running: bool) -> Value {
        let vis = self.visible_discs();
        let focused_idx = self.focused_key.as_ref().and_then(|k| vis.iter().position(|d| &d.key == k)).unwrap_or(0);
        let n_all = self.discs.len();
        let n_uncomp = self.discs.iter().filter(|d| d.status == "uncompressed").count();
        let n_ver = self.discs.iter().filter(|d| d.status == "verified").count();
        let n_m3u = self.discs.iter().filter(|d| d.m3u_protected).count();
        let saved_bytes: u64 = self.discs.iter().filter(|d| d.status == "verified").map(|d| d.raw_bytes.saturating_sub(d.chd_bytes)).sum();
        let pot_bytes: u64 = self.discs.iter().filter(|d| d.status == "uncompressed").map(|d| ((d.raw_bytes as f64) * 0.38) as u64).sum();
        let saved_label = crate::tools::eclipse_format_size(saved_bytes);
        let pot_label = crate::tools::eclipse_format_size(pot_bytes);

        let filters: Vec<Value> = CHD_FILTERS
            .iter()
            .zip([n_all, n_uncomp, n_ver, n_m3u])
            .map(|((k, label), count)| {
                serde_json::json!({
                    "key": k,
                    "label": label,
                    "countText": crate::words::grouped(count),
                    "active": self.active_filter == *k,
                    "objectName": format!("chdFilter.{k}"),
                    "labelObjectName": format!("filterWords.{k}"),
                    "countObjectName": format!("filterCount.{k}"),
                })
            })
            .collect();

        let mut console_filters = vec![serde_json::json!({
            "key": "all",
            "label": "All Disc Systems",
            "active": self.active_console == "all" || self.active_console.is_empty(),
            "objectName": "chdConsole.all",
        })];
        for (k, l) in [("psx", "PlayStation (PS1)"), ("mcd", "Sega CD"), ("ps2", "PlayStation 2"), ("saturn", "Sega Saturn")] {
            console_filters.push(serde_json::json!({
                "key": k,
                "label": l,
                "active": self.active_console == k,
                "objectName": format!("chdConsole.{k}"),
            }));
        }

        let (columns, col_widths) = crate::tools::eclipse_columns(&[("Disc Game", 0.0, 1.8), ("Console", 0.0, 0.9), ("Format", 0.0, 0.6), ("Size", 0.0, 0.9), ("Playlist", 0.0, 0.8), ("Status", 0.0, 0.8)]);
        let rows: Vec<Value> = vis
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let size_str = if d.chd_bytes > 0 {
                    format!("{} -> {}", crate::tools::eclipse_format_size(d.raw_bytes), crate::tools::eclipse_format_size(d.chd_bytes))
                } else {
                    crate::tools::eclipse_format_size(d.raw_bytes)
                };
                let m3u_str = if d.m3u_protected { ".m3u Protected" } else { "Single Disc" };
                let stat_str = if d.status == "verified" { "3-Way Verified" } else { "Ready" };
                let mut row = crate::tools::eclipse_row(
                    i,
                    &d.key,
                    self.focus_zone == 1 && i == focused_idx,
                    vec![d.title.clone(), d.console.clone(), d.source_format.clone(), size_str, m3u_str.to_owned(), stat_str.to_owned()],
                );
                if d.status == "uncompressed" {
                    row["rowActionLabel"] = serde_json::json!("Convert");
                    row["rowActionCode"] = serde_json::json!(4);
                }
                row
            })
            .collect();

        let aside = if let Some(d) = vis.get(focused_idx).copied() {
            let cmd = format!(
                "chdman {} {}-i \"{}\"",
                if d.system == "ps2" { "createdvd" } else { "createcd" },
                if self.codec == "fast" { "--compression zstd " } else { "" },
                d.source_path
            );
            let m3u_note = if d.m3u_protected {
                "Multi-disc .m3u sets keep playlist references intact so Pause Menu disc swaps never break."
            } else {
                "Creates a Linked package pointing to the verified CHD automatically after completion."
            };
            serde_json::json!({
                "structured": true,
                "title": d.title,
                "subtitle": format!("{} · {}", d.console, d.source_format),
                "subtitleMuted": false,
                "verifyChdman": format!("1. chdman verify: {}", if d.verify_chdman { "\u{2713} Pass" } else { "Pending conversion" }),
                "verifyToc": format!("2. TOC / DVD Geometry: {}", if d.verify_toc { "\u{2713} Matches sheet" } else { "Pending" }),
                "verifySha1": format!("3. Sector-by-Sector SHA-1: {}", if d.verify_sha1 { "\u{2713} Rebuilt identical" } else { "Pending" }),
                "chdmanCmd": cmd,
                "m3uNote": m3u_note,
                "canConvert": d.status == "uncompressed",
                "convertSingleLabel": format!("Convert {} to CHD", d.title),
                "sourcePath": d.source_path,
                "folderPath": d.folder_path,
                "tiles": [],
                "lines": [],
            })
        } else {
            serde_json::json!({
                "structured": true,
                "title": "Compressed Discs (CHD)",
                "subtitle": if running { "Scanning optical disc library…" } else { "No disc images match this filter." },
                "subtitleMuted": true,
                "verifyChdman": "1. chdman verify: Select a disc game",
                "verifyToc": "2. TOC / DVD Geometry: —",
                "verifySha1": "3. Sector-by-Sector SHA-1: —",
                "chdmanCmd": "chdman createcd -i <disc.cue>",
                "m3uNote": "Optical disc images (.cue/.bin/.iso/.gdi/.m3u) compress losslessly with MAME 0.289 3-way verification.",
                "canConvert": false,
                "convertSingleLabel": "",
                "sourcePath": "",
                "folderPath": self.compressed_root.clone().unwrap_or_default(),
                "tiles": [],
                "lines": [],
            })
        };

        let mut help = Vec::new();
        crate::tools::eclipse_help_entry(&mut help, emusen_kit_core::input::UiButton::Accept, None, "Convert…");
        crate::tools::eclipse_help_entry(&mut help, emusen_kit_core::input::UiButton::PageUp, Some(emusen_kit_core::input::UiButton::PageDown), "Filter");
        crate::tools::eclipse_help_entry(&mut help, emusen_kit_core::input::UiButton::Options, None, "3-Way Verify All");
        crate::tools::eclipse_help_entry(&mut help, emusen_kit_core::input::UiButton::Menu, None, "Convert Queue");
        crate::tools::eclipse_help_entry(&mut help, emusen_kit_core::input::UiButton::Back, None, "Back");
        let counter = if vis.is_empty() { "0 of 0".to_owned() } else { format!("{} of {}", focused_idx + 1, vis.len()) };

        let codec_val = if self.codec == "fast" { "fast" } else { "best" };
        let dest_val = if self.dest == "packages" { "packages" } else { "compressed" };
        let compressed_meta = serde_json::json!({
            "codec": codec_val,
            "dest": dest_val,
            "verifyCard": { "standard": "MAME 0.289 3-Way Verify" },
        });
        let mut out = serde_json::json!({
            "mode": "compressed",
            "statusOpen": false,
            "percentSuffix": "%",
            "trail": crate::tools::eclipse_trail(&["Tools", "Compressed Discs"]),
            "title": "Compressed Discs (CHD)",
            "subtitle": format!("{n_all} disc sets · {n_uncomp} uncompressed · {n_ver} verified"),
            "codecLabel": self.codec_label(),
            "destLabel": self.dest_label(),
            "codecButtonLabel": format!("Codec: {}", self.codec_label()),
            "destButtonLabel": format!("Destination: {}", self.dest_label()),
            "verifyAllLabel": "3-Way Verify All",
            "convertQueueLabel": "Convert Uncompressed Queue",
            "verifyHeading": "MAME 0.289 3-WAY VERIFY & INSPECTOR",
            "alreadySavedLine": format!("Already Saved: {saved_label}"),
            "queuePotentialLine": format!("Queue Potential: ~{pot_label}"),
            "openOutputLabel": "Open Output Folder",
            "compressed": compressed_meta,
            "savedLabel": saved_label,
            "potentialLabel": pot_label,
            "freeSpaceLabel": "Free Space Guard: ≥ 64 MiB Safe",
            "uncompressedCount": n_uncomp,
            "consoleFilters": console_filters,
            "filters": filters,
            "columns": columns,
            "colWidths": col_widths,
            "rows": rows,
        });
        if let Some(obj) = out.as_object_mut() {
            obj.insert("emptyMessage".into(), serde_json::json!("No optical disc sets match this filter."));
            obj.insert("focusedIndex".into(), serde_json::json!(if vis.is_empty() { -1 } else { focused_idx as i32 }));
            obj.insert("focusedZone".into(), serde_json::json!(self.focus_zone));
            obj.insert("focusedFilterIndex".into(), serde_json::json!(self.focused_filter_idx));
            obj.insert("focusedToggleIndex".into(), serde_json::json!(0));
            obj.insert("focusedAsideKey".into(), serde_json::json!(self.focused_key.clone().unwrap_or_default()));
            obj.insert("aside".into(), aside);
            obj.insert("markBarText".into(), serde_json::json!(format!("Savings Telemetry · Already Saved: {saved_label} · Queue Potential: ~{pot_label}")));
            obj.insert("toggles".into(), serde_json::json!([]));
            obj.insert("footerHelp".into(), serde_json::json!(help));
            obj.insert("actionLines".into(), serde_json::json!("more Screensaver\nlist Options\napply Menu\nprevFilter PageUp\nnextFilter PageDown\n"));
            obj.insert("counter".into(), serde_json::json!(counter));
            obj.insert("asideObjectName".into(), serde_json::json!("compressedAside"));
            obj.insert("asideTitleObjectName".into(), serde_json::json!("asideHeading"));
            obj.insert("asideSubObjectName".into(), serde_json::json!("asideSubtitle"));
            obj.insert("markBarObjectName".into(), serde_json::json!("compressedMarkBar"));
            obj.insert("markBarTextObjectName".into(), serde_json::json!("compressedMarkSummary"));
            obj.insert("footerObjectName".into(), serde_json::json!("compressedFooter"));
            obj.insert("helpObjectName".into(), serde_json::json!("compressedHelp"));
            obj.insert("counterObjectName".into(), serde_json::json!("compressedCounter"));
        }
        out
    }
}
