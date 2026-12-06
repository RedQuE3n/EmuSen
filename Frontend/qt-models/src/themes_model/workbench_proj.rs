use super::qobject;
use crate::search_eclipse::{help_entry, help_pair};
use crate::themes::{self, Checked, InspectorRowKind, Kind, Row};
use core::pin::Pin;
use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use emusen_kit_core::input::UiButton;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

fn axis_order_label(key: &str) -> &'static str {
    match key {
        "Variant" => "Variant",
        "ColorScheme" => "Color Scheme",
        "AspectRatio" => "Aspect Ratio",
        "FontSize" => "Font Size",
        "Transitions" => "Transitions",
        "Language" => "Language",
        _ => "Option",
    }
}

pub(super) const AXIS_KEYS: [&str; 6] = ["Variant", "ColorScheme", "AspectRatio", "FontSize", "Transitions", "Language"];

impl qobject::ThemesModel {
    fn mode_compat_counts(&self) -> (usize, usize, usize, usize) {
        if self.wb_mode == "catalog" {
            let total = self.catalog.len();
            let verified = self.catalog.iter().filter(|c| c.compat.eq_ignore_ascii_case("verified")).count();
            let compatible = self.catalog.iter().filter(|c| c.compat.eq_ignore_ascii_case("compatible")).count();
            let experimental = self.catalog.iter().filter(|c| c.compat.eq_ignore_ascii_case("experimental")).count();
            (total, verified, compatible, experimental)
        } else {
            let total = self.rows.len();
            let verified = self.rows.iter().filter(|r| r.checked == Checked::Ok).count();
            let experimental = self.rows.iter().filter(|r| matches!(r.checked, Checked::Findings(_))).count();
            let compatible = total.saturating_sub(verified + experimental);
            (total, verified, compatible, experimental)
        }
    }

    pub(super) fn filtered_cards(&self) -> Vec<Value> {
        let fmt = self.wb_format.as_str();
        let cmp = self.wb_compat.as_str();
        let lic = self.wb_licence.as_str();
        let licence_matches = |l: &str| match lic {
            "oss" => l.contains("MIT") || l.contains("GPL") || l.contains("CC0") || l.contains("Built-In"),
            "nc" => l.contains("NC"),
            _ => true,
        };
        if self.wb_mode == "catalog" {
            let installed_map: HashMap<&str, &Row> = self.rows.iter().map(|r| (r.id.as_str(), r)).collect();
            return self
                .catalog
                .iter()
                .filter(|c| {
                    (fmt == "all" || fmt == "esde")
                        && (cmp == "all" || c.compat.eq_ignore_ascii_case(cmp))
                        && licence_matches(&c.licence)
                })
                .map(|c| {
                    let inst_row = installed_map.get(c.id.as_str()).copied();
                    let is_inst = inst_row.is_some();
                    let in_use = inst_row.is_some_and(|r| r.current);
                    let usable = inst_row.is_some_and(Row::usable);
                    let preview = c
                        .screenshots
                        .first()
                        .and_then(|s| {
                            let dest = themes::preview_cache_file(self.store.as_deref(), &c.id, 0, &s.image);
                            (dest.is_file() && std::fs::metadata(&dest).is_ok_and(|m| m.len() > 0))
                                .then(|| crate::game_model::cover_url(&dest.to_string_lossy()))
                        })
                        .unwrap_or_default();
                    let variant_label = c.variants.first().map(String::as_str).unwrap_or("Default");
                    let scheme_label = c.color_schemes.first().map(String::as_str).unwrap_or("Dark");
                    let short_commit = if c.commit.len() >= 7 { &c.commit[..7] } else { c.commit.as_str() };
                    let commit_seg = if short_commit.is_empty() { "main" } else { short_commit };
                    let findings = if !c.notes.is_empty() {
                        c.notes.clone()
                    } else {
                        format!("{} · ES-DE Survey", themes::rating_badge(&c.rating))
                    };
                    json!({
                        "id": c.id,
                        "name": c.name,
                        "author": c.author,
                        "format": "ES-DE (.xml)",
                        "isEsde": true,
                        "licence": c.licence,
                        "compat": c.compat,
                        "rating": c.rating,
                        "ratingBadge": themes::rating_badge(&c.rating),
                        "variants": variant_label,
                        "scheme": scheme_label,
                        "preview": preview,
                        "current": in_use,
                        "usable": usable,
                        "installed": is_inst,
                        "line": format!("{} · {} · {}", c.author, commit_seg, c.licence),
                        "findings": findings,
                        "accent": c.accent,
                        "shotCount": c.screenshots.len(),
                    })
                })
                .collect();
        }
        self.rows
            .iter()
            .filter(|r| {
                let is_esde = r.kind == Kind::Esde;
                let fmt_ok = match fmt {
                    "qml" => !is_esde,
                    "esde" => is_esde,
                    _ => true,
                };
                let compat_label = match &r.checked {
                    Checked::Ok => "verified",
                    Checked::Findings(_) => "experimental",
                    _ => "compatible",
                };
                let cmp_ok = cmp == "all" || cmp == compat_label;
                fmt_ok && cmp_ok && licence_matches(&r.licence)
            })
            .map(|r| {
                let is_esde = r.kind == Kind::Esde;
                let compat = match &r.checked {
                    Checked::Ok => "Verified",
                    Checked::Findings(_) => "Experimental",
                    _ => "Compatible",
                };
                let cat = self.catalog_entry(&r.id);
                let accent = if r.id == "eclipse" {
                    "#F3C9D2"
                } else if r.id == "emusen" {
                    "#45C49E"
                } else if let Some(c) = cat {
                    c.accent.as_str()
                } else if is_esde {
                    "#60A5FA"
                } else {
                    "#A78BFA"
                };
                let mut preview = r.preview.clone();
                if preview.is_empty() {
                    if let Some(c) = cat {
                        if let Some(s) = c.screenshots.first() {
                            let dest = themes::preview_cache_file(self.store.as_deref(), &c.id, 0, &s.image);
                            if dest.is_file() && std::fs::metadata(&dest).is_ok_and(|m| m.len() > 0) {
                                preview = crate::game_model::cover_url(&dest.to_string_lossy());
                            }
                        }
                    }
                }
                let author = if !r.author.is_empty() {
                    r.author.as_str()
                } else if let Some(c) = cat {
                    c.author.as_str()
                } else {
                    "Community"
                };
                let licence = if r.licence != "ES-DE" && !r.licence.is_empty() {
                    r.licence.as_str()
                } else if let Some(c) = cat {
                    c.licence.as_str()
                } else {
                    "ES-DE"
                };
                json!({
                    "id": r.id,
                    "name": r.name,
                    "author": author,
                    "format": if is_esde { "ES-DE (.xml)" } else { "EmuSen QML" },
                    "isEsde": is_esde,
                    "licence": licence,
                    "compat": compat,
                    "rating": if compat == "Verified" { "full" } else if compat == "Experimental" { "fails" } else { "major" },
                    "ratingBadge": if r.current { "Active" } else if compat == "Verified" { "Verified Clean" } else { compat },
                    "variants": if r.variants.is_empty() { "Default" } else { r.variants.as_str() },
                    "scheme": if r.id == "eclipse" { "Night / Dawn / Dusk" } else { "Dark" },
                    "preview": preview,
                    "current": r.current,
                    "usable": r.usable(),
                    "installed": true,
                    "line": r.line(),
                    "findings": r.findings(),
                    "accent": accent,
                    "shotCount": cat.map_or(if preview.is_empty() { 0 } else { 1 }, |c| c.screenshots.len().max(if preview.is_empty() { 0 } else { 1 })),
                })
            })
            .collect()
    }

    pub(super) fn build_axes_for(&self, sel: &Value) -> Vec<(Value, bool)> {
        let sel_id = sel["id"].as_str().unwrap_or("");
        let esde_choices = self
            .esde
            .as_ref()
            .filter(|e| e.id == sel_id)
            .map(|e| e.choices.as_slice())
            .or_else(|| self.installed_esde_choices.get(sel_id).map(Vec::as_slice));
        let cat = self.catalog_entry(sel_id);
        let preview_pos = self.preview_axis_pos.get(sel_id).copied().unwrap_or([0; 6]);
        let mut out = Vec::with_capacity(6);
        for (idx, key) in AXIS_KEYS.iter().enumerate() {
            let label = axis_order_label(key);
            if let Some(choice) = esde_choices.and_then(|list| list.iter().find(|c| c.key == *key)) {
                let val = choice.value();
                let editable = choice.options.len() > 1;
                let display = if editable { format!("{val} \u{25C0}\u{25B6}") } else { val.to_owned() };
                out.push((
                    json!({ "index": idx, "key": key, "label": label, "value": val, "displayValue": display, "editable": editable }),
                    editable,
                ));
                continue;
            }
            let opts: Vec<String> = match (cat, *key) {
                (Some(c), "Variant") => c.variants.clone(),
                (Some(c), "ColorScheme") => c.color_schemes.clone(),
                (Some(c), "AspectRatio") => c.aspect_ratios.clone(),
                (Some(c), "FontSize") => c.font_sizes.clone(),
                (Some(c), "Transitions") => c.transitions.clone(),
                (Some(c), "Language") => c.languages.clone(),
                _ => Vec::new(),
            };
            if !opts.is_empty() {
                let pos = preview_pos[idx] % opts.len();
                let val = opts[pos].as_str();
                let editable = opts.len() > 1;
                let display = if editable { format!("{val} \u{25C0}\u{25B6}") } else { val.to_owned() };
                out.push((
                    json!({ "index": idx, "key": key, "label": label, "value": val, "displayValue": display, "editable": editable }),
                    editable,
                ));
                continue;
            }
            let fallback = match *key {
                "Variant" => sel["variants"].as_str().unwrap_or("Default"),
                "ColorScheme" => sel["scheme"].as_str().unwrap_or("Dark"),
                "AspectRatio" => "Automatic",
                "FontSize" => "Default",
                "Transitions" => "Slide",
                "Language" => "English",
                _ => "Default",
            };
            out.push((
                json!({ "index": idx, "key": key, "label": label, "value": fallback, "displayValue": fallback, "editable": false }),
                false,
            ));
        }
        out
    }

    pub(super) fn inspector_rows_for(&self, sel: &Value, axes: &[(Value, bool)]) -> Vec<InspectorRowKind> {
        let installed = sel["installed"].as_bool().unwrap_or(false);
        let mut rows = Vec::with_capacity(12);
        rows.push(InspectorRowKind::PreviewStage);
        rows.push(InspectorRowKind::PreviewMode);
        for (idx, (_, editable)) in axes.iter().enumerate() {
            rows.push(InspectorRowKind::Axis { index: idx, editable: *editable });
        }
        rows.push(InspectorRowKind::ActionFullPreview);
        if installed {
            rows.push(InspectorRowKind::ActionVerify);
        }
        rows.push(InspectorRowKind::ActionPrimary);
        rows.push(InspectorRowKind::ActionOpenFolder);
        rows
    }

    fn build_footer_help(&self, sel: &Value) -> Vec<Value> {
        if self.nav.modal_open {
            let installed = sel["installed"].as_bool().unwrap_or(false);
            let in_use = sel["current"].as_bool().unwrap_or(false);
            let action = if !installed {
                "Download & Install"
            } else if in_use {
                "Active Theme"
            } else {
                "Apply Theme"
            };
            return vec![
                help_pair(UiButton::PageUp, UiButton::PageDown, "Screenshots", true),
                help_entry(UiButton::Accept, action, true),
                help_entry(UiButton::Back, "Close Preview", true),
            ];
        }
        match self.nav.zone {
            0 => vec![
                help_entry(UiButton::Accept, "Apply Filter", true),
                help_entry(UiButton::Right, "Theme Cards", true),
                help_pair(UiButton::PageUp, UiButton::PageDown, "Installed / Catalog", true),
                help_entry(UiButton::Back, "Back", true),
            ],
            2 => vec![
                help_entry(UiButton::Accept, "Activate / Step", true),
                help_entry(UiButton::Search, "Full Preview", true),
                help_pair(UiButton::PageUp, UiButton::PageDown, "Installed / Catalog", true),
                help_entry(UiButton::Back, "Back", true),
            ],
            _ => {
                let is_catalog = self.wb_mode == "catalog";
                let installed = sel["installed"].as_bool().unwrap_or(false);
                if is_catalog && !installed {
                    vec![
                        help_entry(UiButton::Accept, "Full Preview", true),
                        help_entry(UiButton::Screensaver, "Download & Install", true),
                        help_pair(UiButton::PageUp, UiButton::PageDown, "Installed / Catalog", true),
                        help_entry(UiButton::Back, "Back", true),
                    ]
                } else {
                    vec![
                        help_entry(UiButton::Accept, "Apply Theme", true),
                        help_entry(UiButton::Search, "Full Preview", true),
                        help_entry(UiButton::Screensaver, "Verify Clean", true),
                        help_pair(UiButton::PageUp, UiButton::PageDown, "Installed / Catalog", true),
                        help_entry(UiButton::Back, "Back", true),
                    ]
                }
            }
        }
    }

    pub(super) fn sync_workbench(mut self: Pin<&mut Self>) {
        let mut cards = self.filtered_cards();
        let selected_idx = cards
            .iter()
            .position(|c| c["id"].as_str() == Some(self.wb_selected_id.as_str()))
            .unwrap_or(0);
        if let Some(sel) = cards.get(selected_idx) {
            if let Some(id) = sel["id"].as_str() {
                if self.wb_selected_id != id {
                    let mut r = self.as_mut().rust_mut();
                    r.wb_selected_id = id.to_owned();
                    r.nav.modal_shot = 0;
                }
            }
        }
        let zone = self.nav.zone;
        let modal_open = self.nav.modal_open;
        let installing_id = self.installing_id.clone();
        let install_stage = self.install_stage.clone();
        let install_pct = self.install_pct;
        let install_words = self.install_words.clone();

        for (i, card) in cards.iter_mut().enumerate() {
            let is_sel = i == selected_idx;
            let card_id = card["id"].as_str().unwrap_or("").to_owned();
            let name = card["name"].as_str().unwrap_or("").to_owned();
            let fmt_str = card["format"].as_str().unwrap_or("").to_owned();
            let author = card["author"].as_str().unwrap_or("").to_owned();
            let variants = card["variants"].as_str().unwrap_or("Default").to_owned();
            let scheme = card["scheme"].as_str().unwrap_or("Dark").to_owned();
            let in_use = card["current"].as_bool().unwrap_or(false);
            let installed = card["installed"].as_bool().unwrap_or(false);
            let verified = card["compat"].as_str() == Some("Verified");
            let experimental = card["compat"].as_str() == Some("Experimental");
            let is_installing = installing_id.as_deref() == Some(card_id.as_str());
            card["selected"] = json!(is_sel);
            card["focused"] = json!(is_sel && zone == 1 && !modal_open);
            card["index"] = json!(i);
            card["objectName"] = json!(format!("themeCard.{i}"));
            card["badgeLabel"] = json!(if in_use {
                "In Use"
            } else if installed && self.wb_mode == "catalog" {
                "Installed"
            } else {
                fmt_str.as_str()
            });
            card["authorLine"] = json!(format!("by {author}"));
            card["isVerified"] = json!(verified);
            card["isExperimental"] = json!(experimental);
            card["previewHeading"] = json!(format!("\u{2022} {name} \u{00B7} {fmt_str}"));
            card["previewSub"] = json!(format!("{variants} \u{00B7} {scheme}"));
            card["gamelistCaption"] = json!(format!("Gamelist Stage \u{00B7} {name}"));
            card["installing"] = json!(is_installing);
            card["primaryActionLabel"] = json!(if is_installing {
                if install_stage == "extracting" { "Extracting\u{2026}" } else { "Downloading\u{2026}" }
            } else if !installed {
                "Download & Install"
            } else if in_use {
                "Active Theme \u{2713}"
            } else {
                "Apply Theme"
            });
        }

        let selected = cards.get(selected_idx).cloned().unwrap_or(Value::Null);
        let sel_id = selected["id"].as_str().unwrap_or("").to_owned();
        let (mut sel_shots, mut missing_downloads) = if sel_id.is_empty() {
            (Vec::new(), Vec::new())
        } else {
            self.screenshots_for(&sel_id)
        };

        // Queue first-screenshot downloads for cards missing previews in both installed and catalog modes.
        let mut bg_jobs: Vec<(String, PathBuf)> = Vec::new();
        let mut queued_urls: HashSet<String> = HashSet::new();
        for (_, url, dest) in missing_downloads.drain(..) {
            if queued_urls.insert(url.clone()) {
                bg_jobs.push((url, dest));
            }
        }
        if !cards.is_empty() {
            let allow_loopback = self.allow_loopback();
            let store = self.store.as_deref();
            let range = if self.wb_mode == "catalog" {
                selected_idx.saturating_sub(2)..(selected_idx + 12).min(cards.len())
            } else {
                0..cards.len()
            };
            for card in &cards[range] {
                if !card["preview"].as_str().unwrap_or("").is_empty() {
                    continue;
                }
                if let Some(cid) = card["id"].as_str() {
                    if let Some(cat) = self.catalog_entry(cid) {
                        if let Some(s) = cat.screenshots.first() {
                            if themes::is_allowed_screenshot_url(&s.image, allow_loopback) {
                                let dest = themes::preview_cache_file(store, &cat.id, 0, &s.image);
                                let has_file = dest.is_file() && std::fs::metadata(&dest).is_ok_and(|m| m.len() > 0);
                                if !has_file
                                    && !self.in_flight_previews.contains(&s.image)
                                    && !self.failed_previews.contains(&s.image)
                                    && queued_urls.insert(s.image.clone())
                                {
                                    bg_jobs.push((s.image.clone(), dest));
                                }
                            }
                        }
                    }
                }
            }
        }

        let axes_built = self.build_axes_for(&selected);
        let inspector_rows = self.inspector_rows_for(&selected, &axes_built);
        self.as_mut().rust_mut().nav.clamp_inspector(inspector_rows.len());
        let insp_focus = self.nav.inspector_idx as usize;
        let insp_active = zone == 2 && !modal_open;
        let focused_insp = insp_active.then(|| inspector_rows.get(insp_focus).copied()).flatten();

        let axes: Vec<Value> = axes_built
            .into_iter()
            .enumerate()
            .map(|(idx, (mut obj, _))| {
                obj["focused"] = json!(matches!(focused_insp, Some(InspectorRowKind::Axis { index, .. }) if index == idx));
                obj
            })
            .collect();

        let f_active = zone == 0 && !modal_open;
        let f_idx = self.nav.filter_idx;
        let format_chips = [("all", "All Formats"), ("qml", "EmuSen QML"), ("esde", "ES-DE (.xml)")]
            .iter()
            .enumerate()
            .map(|(i, (k, l))| json!({ "key": k, "label": l, "active": self.wb_format == *k, "focused": f_active && f_idx == i as i32 }))
            .collect::<Vec<_>>();
        let (all_n, ver_n, cmp_n, exp_n) = self.mode_compat_counts();
        let compat_chips = [
            ("all", format!("All ({all_n})")),
            ("verified", format!("Verified Clean ({ver_n})")),
            ("compatible", format!("Compatible ({cmp_n})")),
            ("experimental", format!("Experimental ({exp_n})")),
        ]
        .iter()
        .enumerate()
        .map(|(i, (k, l))| json!({ "key": k, "label": l, "active": self.wb_compat == *k, "focused": f_active && f_idx == (3 + i) as i32 }))
        .collect::<Vec<_>>();
        let licence_chips = [
            ("all", "All Licences"),
            ("oss", "Open Source (MIT/GPL/CC0)"),
            ("nc", "Non-Commercial (CC BY-NC-SA)"),
        ]
        .iter()
        .enumerate()
        .map(|(i, (k, l))| json!({ "key": k, "label": l, "active": self.wb_licence == *k, "focused": f_active && f_idx == (7 + i) as i32 }))
        .collect::<Vec<_>>();
        let splash_chips = ["Eclipse", "Moonrise"]
            .iter()
            .enumerate()
            .map(|(i, k)| json!({ "key": k, "label": k, "active": self.wb_splash_pool == *k, "focused": f_active && f_idx == (10 + i) as i32 }))
            .collect::<Vec<_>>();
        let preview_chips = [("home", "Home"), ("gamelist", "Gamelist"), ("splash", "Splash")]
            .iter()
            .map(|(k, l)| json!({ "key": k, "label": l, "active": self.wb_preview_view == *k }))
            .collect::<Vec<_>>();

        // Build full-screen preview modal payload.
        let shot_count = sel_shots.len();
        let shot_idx = if shot_count == 0 { 0 } else { self.nav.modal_shot.min(shot_count - 1) };
        if self.nav.modal_shot != shot_idx {
            self.as_mut().rust_mut().nav.modal_shot = shot_idx;
        }
        for (i, sh) in sel_shots.iter_mut().enumerate() {
            sh["active"] = json!(i == shot_idx);
        }
        let cur_shot = sel_shots.get(shot_idx);
        let cur_img = cur_shot
            .and_then(|s| s["image"].as_str())
            .filter(|s| !s.is_empty())
            .or_else(|| selected["preview"].as_str())
            .unwrap_or("")
            .to_owned();
        let cur_cap = cur_shot
            .and_then(|s| s["caption"].as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| selected["previewSub"].as_str().unwrap_or(""))
            .to_owned();
        let cur_loading = cur_shot.and_then(|s| s["loading"].as_bool()).unwrap_or(false);
        let cat_meta = self.catalog_entry(&sel_id);
        let variants_text = cat_meta
            .filter(|c| !c.variants.is_empty())
            .map(|c| c.variants.join(" · "))
            .unwrap_or_else(|| selected["variants"].as_str().unwrap_or("Default").to_owned());
        let schemes_text = cat_meta
            .filter(|c| !c.color_schemes.is_empty())
            .map(|c| c.color_schemes.join(" · "))
            .unwrap_or_else(|| selected["scheme"].as_str().unwrap_or("Dark").to_owned());
        let ratios_text = cat_meta
            .filter(|c| !c.aspect_ratios.is_empty())
            .map(|c| c.aspect_ratios.join(" · "))
            .unwrap_or_else(|| "16:10 · 16:9 · 4:3".to_owned());
        let missing_count = cat_meta.map_or(0, |c| c.missing.len());
        let notes = cat_meta
            .filter(|c| !c.notes.is_empty())
            .map(|c| c.notes.clone())
            .unwrap_or_else(|| selected["findings"].as_str().unwrap_or("").to_owned());
        let modal_installing = installing_id.as_deref() == Some(sel_id.as_str());
        let mut modal_payload = json!({
            "open": modal_open,
            "id": sel_id,
            "name": selected["name"].as_str().unwrap_or(""),
            "author": selected["author"].as_str().unwrap_or(""),
            "licence": selected["licence"].as_str().unwrap_or(""),
            "line": selected["line"].as_str().unwrap_or(""),
            "format": selected["format"].as_str().unwrap_or(""),
            "compat": selected["compat"].as_str().unwrap_or(""),
            "ratingBadge": selected["ratingBadge"].as_str().unwrap_or(""),
            "isVerified": selected["isVerified"].as_bool().unwrap_or(false),
            "isExperimental": selected["isExperimental"].as_bool().unwrap_or(false),
            "notes": notes,
            "missingCount": missing_count,
            "variantsText": variants_text,
            "schemesText": schemes_text,
            "ratiosText": ratios_text,
            "shotIndex": shot_idx,
            "shotCount": shot_count,
            "shotCounter": if shot_count > 0 { format!("{} / {}", shot_idx + 1, shot_count) } else { "Preview".to_owned() },
            "currentImage": cur_img,
            "currentCaption": cur_cap,
            "currentLoading": cur_loading,
            "shots": sel_shots,
            "installed": selected["installed"].as_bool().unwrap_or(false),
            "current": selected["current"].as_bool().unwrap_or(false),
            "usable": selected["usable"].as_bool().unwrap_or(false),
            "installing": modal_installing,
            "installStage": if modal_installing { install_stage.as_str() } else { "" },
            "installProgress": if modal_installing { install_pct } else { 0.0 },
            "installWords": if modal_installing { install_words.as_str() } else { "" },
            "primaryLabel": selected["primaryActionLabel"].as_str().unwrap_or("Apply Theme"),
            "accent": selected["accent"].as_str().unwrap_or("#F3C9D2"),
        });
        if let Some(m) = modal_payload.as_object_mut() {
            m.insert("prevGlyph".into(), json!("\u{25C0}"));
            m.insert("nextGlyph".into(), json!("\u{25B6}"));
        }

        let words = json!({
            "crumbSettings": "Settings & Tools",
            "crumbSep": "/",
            "crumbTools": "Tools",
            "title": "Themes & ES-DE",
            "checkAll": "Check All Clean",
            "openFolder": "Open Themes Folder",
            "fullPreview": "Full Preview",
            "formatHeading": "FORMAT",
            "compatHeading": "ES-DE SURVEY COMPATIBILITY",
            "licenceHeading": "LICENCE",
            "splashHeading": "STARTUP SPLASH POOL",
            "axesHeading": "6 LIVE ES-DE THEME AXES",
            "verifyClean": "Verify Clean",
            "libraryPreview": "Library Preview",
            "resumePlay": "Resume Play",
            "livePreview": "Live Preview",
            "emptyCatalog": "No themes match the active filters.",
            "modalVariants": "VARIANTS",
            "modalSchemes": "COLOR SCHEMES",
            "modalRatios": "ASPECT RATIOS",
            "modalSurvey": "ES-DE COMPATIBILITY SURVEY",
            "modalClose": "Close",
            "modalLoadingShot": "Loading screenshot preview\u{2026}",
        });
        let catalog_count = self.catalog.len();
        let active_notice = if installing_id.is_some() && !install_words.is_empty() {
            install_words.clone()
        } else {
            self.wb_notice.clone()
        };
        let mut payload = json!({
            "mode": self.wb_mode,
            "isInstalledMode": self.wb_mode != "catalog",
            "isCatalogMode": self.wb_mode == "catalog",
            "installedModeKey": "installed",
            "catalogModeKey": "catalog",
            "installedCount": self.rows.len(),
            "catalogCount": catalog_count,
            "installedTabLabel": format!("Installed Themes ({})", self.rows.len()),
            "catalogTabLabel": format!("Theme Catalog ({catalog_count} ES-DE)"),
            "formatFilter": self.wb_format,
            "compatFilter": self.wb_compat,
            "licenceFilter": self.wb_licence,
            "previewView": self.wb_preview_view,
            "isHomePreview": self.wb_preview_view == "home",
            "isGamelistPreview": self.wb_preview_view == "gamelist",
            "isSplashPreview": self.wb_preview_view == "splash",
            "splashPool": self.wb_splash_pool,
            "splashCaption": format!("Splash Pool: {}", self.wb_splash_pool),
            "accentTint": selected["accent"].as_str().unwrap_or("#F3C9D2"),
            "focusZone": zone,
            "filterFocus": f_idx,
            "inspectorFocus": self.nav.inspector_idx,
            "selectedIndex": selected_idx,
        });
        let cards_val = Value::Array(cards);
        let cards_q = QString::from(cards_val.to_string().as_str());
        if let Some(obj) = payload.as_object_mut() {
            obj.insert("previewStageFocused".into(), json!(matches!(focused_insp, Some(InspectorRowKind::PreviewStage))));
            obj.insert("previewModeFocused".into(), json!(matches!(focused_insp, Some(InspectorRowKind::PreviewMode))));
            obj.insert("fullPreviewFocused".into(), json!(matches!(focused_insp, Some(InspectorRowKind::ActionFullPreview))));
            obj.insert("verifyFocused".into(), json!(matches!(focused_insp, Some(InspectorRowKind::ActionVerify))));
            obj.insert("primaryFocused".into(), json!(matches!(focused_insp, Some(InspectorRowKind::ActionPrimary))));
            obj.insert("openFolderFocused".into(), json!(matches!(focused_insp, Some(InspectorRowKind::ActionOpenFolder))));
            obj.insert("installing".into(), json!(installing_id.is_some()));
            obj.insert("installProgress".into(), json!(install_pct));
            obj.insert("installWords".into(), json!(install_words));
            obj.insert("formatChips".into(), json!(format_chips));
            obj.insert("compatChips".into(), json!(compat_chips));
            obj.insert("licenceChips".into(), json!(licence_chips));
            obj.insert("splashChips".into(), json!(splash_chips));
            obj.insert("previewChips".into(), json!(preview_chips));
            obj.insert("words".into(), words);
            obj.insert("notice".into(), json!(active_notice));
            obj.insert("cards".into(), cards_val);
            obj.insert("selected".into(), selected.clone());
            obj.insert("axes".into(), json!(axes));
            obj.insert("modal".into(), modal_payload);
        }
        let help_entries = self.build_footer_help(&selected);
        let help_str = QString::from(Value::Array(help_entries).to_string().as_str());
        if self.footer_help != help_str {
            self.as_mut().rust_mut().footer_help = help_str;
            self.as_mut().footer_help_changed();
        }
        if self.cards_json != cards_q {
            self.as_mut().rust_mut().cards_json = cards_q;
            self.as_mut().cards_json_changed();
        }
        let text = payload.to_string();
        let q = QString::from(text.as_str());
        if self.workbench_json != q {
            self.as_mut().rust_mut().workbench_json = q;
            self.as_mut().rust_mut().workbench = crate::eclipse_list_model::json_to_variant(&text);
            self.as_mut().workbench_json_changed();
            self.as_mut().workbench_changed();
        }
        self.queue_preview_downloads(bg_jobs);
    }
}
