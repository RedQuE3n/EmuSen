// Library, layers, and package-page JSON projections with storage and byte formatting helpers.

use super::*;
use emusen_kit_core::input::UiButton;

impl EclipsePackages {
    pub fn projection(&self, running: bool) -> Value {
        match self.screen_code() {
            SCREEN_LAYERS => self.layers_projection(running),
            SCREEN_PAGE => self.page_projection(running),
            _ => self.library_projection(running),
        }
    }

    fn storage_metrics(&self) -> (u64, u64, u64, usize) {
        let mut pkg_bytes = 0u64;
        let mut pkg_count = 0usize;
        let mut rom_bytes = 0u64;
        for e in &self.entries {
            if e.packaged {
                pkg_count += 1;
                pkg_bytes = pkg_bytes.saturating_add(e.folder_bytes);
                if e.mode == "linked" {
                    rom_bytes = rom_bytes.saturating_add(e.game_bytes);
                }
            } else {
                rom_bytes = rom_bytes.saturating_add(e.game_bytes);
                if e.is_chd {
                    pkg_count += 1;
                    pkg_bytes = pkg_bytes.saturating_add(e.game_bytes);
                }
            }
        }
        let free = self.disk_free_bytes;
        (pkg_bytes, rom_bytes, free, pkg_count)
    }

    fn library_projection(&self, running: bool) -> Value {
        let (pkg_bytes, rom_bytes, free_bytes, pkg_count) = self.storage_metrics();
        let total = pkg_bytes.saturating_add(rom_bytes).saturating_add(free_bytes);
        let (seg_pkg, seg_rom, seg_free) = storage_ratios(pkg_bytes, rom_bytes, free_bytes, total);

        let filters: Vec<Value> = FILTERS
            .iter()
            .map(|(k, label)| {
                let count = self
                    .entries
                    .iter()
                    .filter(|e| self.matches_scope_and_search(e) && Self::matches_filter(e, k))
                    .count();
                json!({
                    "key": k,
                    "label": label,
                    "count": format!("{count}"),
                    "selected": *k == self.active_filter,
                })
            })
            .collect();

        let shown = self.filtered_entries();
        let focused = self.focused_entry().cloned();
        let focused_key = focused.as_ref().map(|e| e.key.clone()).unwrap_or_default();
        let focused_idx = shown.iter().position(|e| e.key == focused_key).unwrap_or(0);

        let rows: Vec<Value> = shown
            .iter()
            .enumerate()
            .map(|(idx, e)| {
                let queued = self.batch_queue.get(&e.key).copied();
                let (badge_text, badge_kind) = if let Some(kind) = queued {
                    (format!("{} · Queued", kind.short_tag()), 1i32)
                } else if e.needs_check() {
                    (e.status_label(), 2i32)
                } else if e.convertible {
                    ("Can convert".to_owned(), 0i32)
                } else if e.packaged {
                    ("Healthy".to_owned(), 0i32)
                } else {
                    ("Unpackaged".to_owned(), 0i32)
                };
                let patch_note = if !e.patches.is_empty() {
                    let noun = if e.patches.len() == 1 { "patch" } else { "patches" };
                    format!(" · {} {noun}", e.patches.len())
                } else {
                    String::new()
                };
                let subtitle = if e.packaged {
                    let mode_label = if e.mode == "self-contained" { "Self-contained" } else { "Linked package" };
                    let chd_note = if e.is_chd { " · Converted to CHD" } else { "" };
                    format!("{} · {mode_label}{patch_note}{chd_note}", e.console)
                } else if e.convertible {
                    format!("{} · Disc image · Convertible to CHD", e.console)
                } else {
                    format!("{} · ROM in library · Not packaged", e.console)
                };
                json!({
                    "key": e.key,
                    "index": idx,
                    "title": e.title,
                    "subtitle": subtitle,
                    "badgeText": badge_text,
                    "badgeKind": badge_kind,
                    "sizeText": format_bytes(e.display_bytes()),
                    "focused": e.key == focused_key,
                })
            })
            .collect();

        let inspector = match focused {
            Some(ref e) => {
                let mode_text = if !e.packaged {
                    "Not packaged"
                } else if e.mode == "self-contained" {
                    "Self-contained"
                } else {
                    "Linked"
                };
                let kind_word = if !e.packaged {
                    "ROM in library"
                } else if e.mode == "self-contained" {
                    "Self-contained"
                } else {
                    "Linked package"
                };
                let patch_text = if e.is_disc {
                    "Cartridge only".to_owned()
                } else if e.patches.is_empty() {
                    "None".to_owned()
                } else {
                    let fmts: BTreeSet<String> = e.patches.iter().map(|p| p.format.to_ascii_uppercase()).collect();
                    let fmt_str = fmts.into_iter().collect::<Vec<_>>().join(", ");
                    let noun = if e.patches.len() == 1 { "layer" } else { "layers" };
                    format!("{} {noun} ({fmt_str})", e.patches.len())
                };
                let id_text = if !e.packaged || e.patches.is_empty() {
                    "Original dump"
                } else if e.identity == "patched" {
                    "Patched"
                } else {
                    "Original dump"
                };
                let space_text = if e.packaged {
                    format_bytes(e.display_bytes())
                } else {
                    format!("{} in ~", format_bytes(e.game_bytes))
                };
                let kv = vec![
                    json!({ "k": "Package", "v": mode_text, "warn": false }),
                    json!({ "k": "Status", "v": e.status_label(), "warn": e.needs_check() }),
                    json!({ "k": "Soft patches", "v": patch_text, "warn": false }),
                    json!({ "k": "Identity", "v": id_text, "warn": false }),
                    json!({ "k": "Space used", "v": space_text, "warn": false }),
                    json!({ "k": "Format", "v": e.format_label(), "warn": false }),
                ];
                let queued_kind = self.batch_queue.get(&e.key).copied();
                let tile_keys = self.library_tile_keys();
                let tiles: Vec<Value> = tile_keys
                    .iter()
                    .enumerate()
                    .map(|(i, tk)| {
                        if *tk == "layers" {
                            return json!({
                                "key": "layers",
                                "title": "Soft patches",
                                "sub": if e.packaged { "Inspect or edit patch chain" } else { "Make package to add patches" },
                                "enabled": e.packaged && !e.is_disc,
                                "queued": false,
                                "queuedTag": "",
                                "focused": self.focus_zone == 2 && self.focused_tile_idx == i + 1,
                            });
                        }
                        let kind = JobKind::from_key(tk).unwrap();
                        let sub = match kind {
                            JobKind::Convert => if e.convertible { "Convert disc image in place" } else { "For CUE/BIN or ISO discs" },
                            JobKind::MakeLinked => if !e.packaged { "Store saves & patches only" } else { "Already packaged" },
                            JobKind::MakeSelfContained => if e.mode != "self-contained" { "Copy game into Packages/" } else { "Already self-contained" },
                            JobKind::Check => if e.packaged { "Hash files against manifest" } else { "Package first to verify" },
                            JobKind::Zip => if e.mode == "self-contained" { "Bundle for another host" } else { "Needs self-contained" },
                            JobKind::Migrate => if e.packaged { "Saves, states, art & cheats" } else { "Package first to copy" },
                        };
                        let active = queued_kind == Some(kind);
                        json!({
                            "key": tk,
                            "title": kind.title(),
                            "sub": sub,
                            "enabled": e.can_run(kind),
                            "queued": active,
                            "queuedTag": if active { "QUEUED" } else { "" },
                            "focused": self.focus_zone == 2 && self.focused_tile_idx == i + 1,
                        })
                    })
                    .collect();
                let inline_layers: Vec<Value> = e
                    .patches
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        let name = if p.name.is_empty() { p.file.clone() } else { p.name.clone() };
                        let src_crc = p.source_crc32.clone().unwrap_or_else(|| e.dump_crc32.clone());
                        let tgt_crc = p.target_crc32.clone().unwrap_or_else(|| e.patched_crc32.clone());
                        let crc_ok = e.state != "changed" && e.state != "missing";
                        json!({
                            "index": i,
                            "indexKey": i.to_string(),
                            "objectName": format!("inlineLayerRow.{i}"),
                            "layerNum": i + 1,
                            "titleLine": format!("Layer {} \u{00B7} {name}", i + 1),
                            "name": name,
                            "format": p.format.to_ascii_uppercase(),
                            "sourceCrc32": src_crc,
                            "targetCrc32": tgt_crc,
                            "crcMatch": crc_ok,
                            "crcLabel": if crc_ok { "CRC \u{2713}" } else { "Mismatch" },
                            "plannedNote": "Mute Switch / Notes [Planned] \u{00B7} .xdelta [Planned]",
                            "upGlyph": "\u{2191}",
                            "downGlyph": "\u{2193}",
                            "rmGlyph": "\u{2715}",
                            "canUp": i + 1 < e.patches.len(),
                            "canDown": i > 0,
                        })
                    })
                    .collect();
                let save_iso = if e.packaged && !e.patches.is_empty() {
                    if e.patched_crc32.is_empty() {
                        format!("{}.patched.srm", e.title)
                    } else {
                        format!("{}.patched-{}.srm", e.title, e.patched_crc32)
                    }
                } else {
                    "Vanilla (.srm / Card)".to_owned()
                };
                json!({
                    "hasEntry": true,
                    "eyebrow": format!("{} · {kind_word}", e.console),
                    "title": e.title,
                    "path": if e.game_rel.is_empty() { format!("Packages/{}", e.pkg_rel) } else { e.game_rel.clone() },
                    "mode": mode_text,
                    "packaged": e.packaged,
                    "isDisc": e.is_disc,
                    "console": e.console,
                    "identity": if e.identity == "patched" { "Patched" } else { "Original" },
                    "identityButtonLabel": format!("Scraper ID: {}", if e.identity == "patched" { "Patched" } else { "Original" }),
                    "verifyLabel": "Verify",
                    "migrateLabel": "Migrate Saves/Art",
                    "openFolderLabel": "Open Folder",
                    "layersHeading": "SOFT-PATCH LAYERS (IPS \u{00B7} BPS \u{00B7} UPS \u{2264} 64 MiB)",
                    "attachPatchLabel": "+ Attach Patch",
                    "discPlannedLabel": "Disc [Planned]",
                    "discPlannedNote": "Optical disc soft-patching and .xdelta layers are [Planned]. Cartridge ROMs support IPS, BPS, and UPS up to 64 MiB.",
                    "emptyLayersNote": "No soft-patch layers attached. Attach .ips, .bps, or .ups files without modifying library ROMs.",
                    "baseCrc32": if e.dump_crc32.is_empty() { "—".to_owned() } else { format!("0x{}", e.dump_crc32) },
                    "patchedCrc32": if e.patched_crc32.is_empty() { "—".to_owned() } else { format!("0x{}", e.patched_crc32) },
                    "saveIsolation": save_iso,
                    "canAttachPatch": e.packaged && !e.is_disc,
                    "hasFolder": e.open_folder_target().is_some(),
                    "inlineLayers": inline_layers,
                    "kv": kv,
                    "tiles": tiles,
                })
            }
            None => json!({
                "hasEntry": false,
                "eyebrow": "PACKAGES",
                "title": "No games in view",
                "path": "",
                "mode": "",
                "packaged": false,
                "isDisc": false,
                "console": "",
                "identity": "Original",
                "baseCrc32": "—",
                "patchedCrc32": "—",
                "saveIsolation": "",
                "canAttachPatch": false,
                "hasFolder": false,
                "inlineLayers": [],
                "kv": [],
                "tiles": [],
            }),
        };

        let filter_label = FILTERS
            .iter()
            .find(|(k, _)| *k == self.active_filter)
            .map_or("ALL GAMES", |(_, l)| *l)
            .to_ascii_uppercase();
        let batch_n = self.batch_queue.len();
        let batch_summary = if batch_n == 0 {
            "Mark rows with Y or queue jobs on the right".to_owned()
        } else {
            let mut by_kind: BTreeMap<&str, usize> = BTreeMap::new();
            for kind in self.batch_queue.values() {
                *by_kind.entry(kind.short_tag()).or_default() += 1;
            }
            by_kind
                .into_iter()
                .map(|(tag, c)| format!("{c} {tag}"))
                .collect::<Vec<_>>()
                .join(" · ")
        };

        let pos_text = if shown.is_empty() {
            "0 of 0".to_owned()
        } else {
            format!("{} of {}", focused_idx + 1, shown.len())
        };

        let footer_help = json!([
            { "button": UiButton::Accept.index(), "pair": -1, "label": "Open package", "menu": false, "options": false },
            { "button": UiButton::Search.index(), "pair": -1, "label": "Mark for batch", "menu": false, "options": false },
            { "button": UiButton::Screensaver.index(), "pair": -1, "label": "Queue job", "menu": false, "options": false },
            { "button": UiButton::PageUp.index(), "pair": UiButton::PageDown.index(), "label": "Filter", "menu": false, "options": false },
            { "button": UiButton::First.index(), "pair": UiButton::Last.index(), "label": "Console", "menu": false, "options": false },
            { "button": UiButton::Menu.index(), "pair": -1, "label": "Review queue", "menu": true, "options": false },
            { "button": UiButton::Options.index(), "pair": -1, "label": "Search", "menu": false, "options": true },
            { "button": UiButton::Back.index(), "pair": -1, "label": "Back", "menu": false, "options": false },
        ]);

        let cnt_packaged = self.entries.iter().filter(|e| e.packaged).count();
        let cnt_linked = self.entries.iter().filter(|e| e.packaged && e.mode == "linked").count();
        let cnt_self = self.entries.iter().filter(|e| e.packaged && e.mode == "self-contained").count();
        let cnt_patched = self.entries.iter().filter(|e| !e.patches.is_empty()).count();
        let cnt_loose = self.entries.len().saturating_sub(cnt_packaged);
        let storage_summary_line = format!(
            "{cnt_packaged} Packaged \u{00B7} {cnt_linked} Linked \u{00B7} {cnt_self} Self-Contained \u{00B7} {cnt_patched} Soft-Patched \u{00B7} {cnt_loose} Loose"
        );
        let mut out = json!({
            "screen": SCREEN_LIBRARY,
            "busy": running,
            "noticeText": self.notice_text,
            "trailTools": "Tools",
            "trailSep": "/",
            "trailPackages": "Packages",
            "percentSuffix": "%",
            "cntPackaged": cnt_packaged,
            "cntLinked": cnt_linked,
            "cntSelf": cnt_self,
            "cntPatched": cnt_patched,
            "cntLoose": cnt_loose,
            "storageSummaryLine": storage_summary_line,
            "openRootLabel": "Open Packages Folder",
            "hasPackagesRoot": self.packages_root.as_deref().is_some_and(|s| !s.is_empty()),
            "plannedUnpackLabel": "Unpack / .emu [Planned]",
            "storagePkgAmount": format_bytes(pkg_bytes),
            "storagePkgLabel": format!("in {pkg_count} packages & CHDs"),
            "storageRomAmount": format_bytes(rom_bytes),
            "storageRomLabel": "library (~)",
            "storageFreeAmount": format_bytes(free_bytes),
            "storageFreeLabel": "free",
            "storageNote": "Library files in ~ are read in place, never modified",
            "segPkgRatio": seg_pkg,
            "segRomRatio": seg_rom,
            "segFreeRatio": seg_free,
            "filterEyebrow": "Filter · LB / RB",
            "filters": filters,
            "consoleScope": self.console_scope,
            "consoleHint": "LT / RT",
            "batchTitle": "Batch queue",
            "batchChip": format!("{batch_n} marked"),
            "batchSummary": batch_summary,
            "batchBtnKey": "MENU",
            "batchBtnText": "Review & run jobs",
            "batchCount": batch_n,
        });
        if let Value::Object(ref mut m) = out {
            m.insert("centerEyebrow".to_owned(), json!(format!("{filter_label} · {}", shown.len())));
            m.insert("sortEyebrow".to_owned(), json!("Sorted by console, then title"));
            m.insert("rows".to_owned(), json!(rows));
            m.insert("focusedIndex".to_owned(), json!(if shown.is_empty() { -1i32 } else { focused_idx as i32 }));
            m.insert("emptyText".to_owned(), json!("No packages or games match this filter"));
            m.insert("focusZone".to_owned(), json!(self.focus_zone));
            m.insert("ctaFocused".to_owned(), json!(self.focus_zone == 2 && self.focused_tile_idx == 0));
            m.insert("ctaKey".to_owned(), json!("A"));
            m.insert("ctaLabel".to_owned(), json!("Open package page"));
            m.insert("ctaHint".to_owned(), json!("Manifest, tracks & stores ›"));
            m.insert("actionsTitle".to_owned(), json!("Local package & CHD jobs"));
            m.insert("actionsHint".to_owned(), json!("Press X to queue or toggle"));
            m.insert("inspector".to_owned(), inspector);
            m.insert("positionText".to_owned(), json!(pos_text));
            m.insert("footerHelp".to_owned(), footer_help);
        }
        out
    }

    fn layers_projection(&self, running: bool) -> Value {
        let rail_entries = self.layers_entries();
        let active = self.active_layers_entry().cloned();
        let active_key = active.as_ref().map(|e| e.key.clone()).unwrap_or_default();

        let rail: Vec<Value> = rail_entries
            .iter()
            .map(|e| {
                let n = e.patches.len();
                let noun = if n == 1 { "layer" } else { "layers" };
                let mode_word = if e.mode == "self-contained" { "Self-contained" } else { "Linked" };
                json!({
                    "key": e.key,
                    "title": e.title,
                    "countText": format!("{n} {noun}"),
                    "meta": format!("{} · {} · {mode_word}", e.console, e.core_name),
                    "selected": e.key == active_key,
                })
            })
            .collect();

        let (stack_json, inspector_json, header_json, pos_text) = match active {
            Some(ref e) => {
                let n = e.patches.len();
                let total_stack = n + 1;
                let clamped_stack = self.focused_stack_idx.min(total_stack - 1);
                let mut cards = Vec::new();
                for vis_idx in 0..n {
                    let manifest_idx = n - 1 - vis_idx;
                    let p = &e.patches[manifest_idx];
                    let patch_num = manifest_idx + 1;
                    let is_top = vis_idx == 0;
                    let pill = if is_top { format!("#{patch_num} · Top") } else { format!("#{patch_num}") };
                    let role = if is_top { "Active output layer" } else if patch_num == 1 { "First on base dump" } else { "Intermediate" };
                    let link_text = if patch_num > 1 {
                        format!("Applies over Patch #{} output", patch_num - 1)
                    } else if !e.dump_crc32.is_empty() {
                        format!("Applies over base dump (CRC-32 {})", e.dump_crc32)
                    } else {
                        "Applies over base cartridge dump".to_owned()
                    };
                    let name = if p.name.is_empty() { &p.file } else { &p.name };
                    cards.push(json!({
                        "stackIndex": vis_idx,
                        "pill": pill,
                        "name": name,
                        "meta": format!("{} patch · Stored as {}", p.format.to_ascii_uppercase(), p.file),
                        "role": role,
                        "linkText": link_text,
                        "focused": self.layers_zone == 1 && clamped_stack == vis_idx,
                    }));
                }

                let focused_patch = (clamped_stack < n).then(|| &e.patches[n - 1 - clamped_stack]);
                let detail = match focused_patch {
                    Some(p) => {
                        let name = if p.name.is_empty() { &p.file } else { &p.name };
                        let input_val = p
                            .source_crc32
                            .as_deref()
                            .map(|c| format!("CRC-32 {c}"))
                            .or_else(|| p.source_sha1.as_deref().map(short_hex))
                            .unwrap_or_else(|| "Matched base".to_owned());
                        let naming = if e.retroarch_compat { "RetroArch compatible" } else { "Distinct filenames" };
                        json!({
                            "eyebrow": format!("Focused Patch · #{} of {n}", p.index),
                            "title": name,
                            "kv": [
                                { "k": "Format", "v": format!("{} patch", p.format.to_ascii_uppercase()), "ok": false },
                                { "k": "Patch SHA-1", "v": if p.sha1.is_empty() { "—".to_owned() } else { short_hex(&p.sha1) }, "ok": false },
                                { "k": "Input target", "v": input_val, "ok": false },
                                { "k": "Package naming", "v": naming, "ok": e.retroarch_compat },
                            ],
                        })
                    }
                    None => json!({
                        "eyebrow": "Base Dump · Read-only",
                        "title": e.title,
                        "kv": [
                            { "k": "Format", "v": e.format_label(), "ok": false },
                            { "k": "Dump SHA-1", "v": if e.dump_sha1.is_empty() { "—".to_owned() } else { short_hex(&e.dump_sha1) }, "ok": false },
                            { "k": "Dump CRC-32", "v": if e.dump_crc32.is_empty() { "—".to_owned() } else { e.dump_crc32.clone() }, "ok": false },
                            { "k": "Mode", "v": if e.mode == "self-contained" { "Self-contained" } else { "Linked" }, "ok": e.state == "ok" },
                        ],
                    }),
                };

                let out_label = if n == 0 {
                    format!("No soft patches yet — {} launches base dump", e.core_name)
                } else {
                    format!("Resulting image ready for {}", e.core_name)
                };
                let out_meta = if n == 0 {
                    format_bytes(e.game_bytes)
                } else if !e.patched_crc32.is_empty() {
                    format!("{} · Patched CRC-32: {}", format_bytes(e.patched_size.max(e.game_bytes)), e.patched_crc32)
                } else {
                    format_bytes(e.patched_size.max(e.game_bytes))
                };
                let base_ext = if e.dump_ext.is_empty() { "ROM" } else { e.dump_ext.as_str() };
                let base_check = if e.state == "changed" || e.state == "missing" {
                    e.status_label()
                } else {
                    "SHA-1 ✓ untouched".to_owned()
                };
                let header = json!({
                    "hasEntry": true,
                    "eyebrow": format!("{} · CORE: {} · APPLIED BOTTOM TO TOP", e.console.to_ascii_uppercase(), e.core_name.to_ascii_uppercase()),
                    "title": e.title,
                    "outputLabel": out_label,
                    "outputMeta": out_meta,
                    "hasPatches": n > 0,
                    "baseFocused": self.layers_zone == 1 && clamped_stack == n,
                    "baseIndex": n,
                    "basePath": if e.game_rel.is_empty() { e.pkg_rel.clone() } else { e.game_rel.clone() },
                    "baseBadge": format!("{base_ext} · {}", format_bytes(e.game_bytes)),
                    "baseCheck": base_check,
                    "identityText": if e.identity == "patched" { "Patched" } else { "Original" },
                    "canRemove": clamped_stack < n && n > 0,
                });
                (json!(cards), detail, header, format!("{} of {total_stack}", clamped_stack + 1))
            }
            None => (
                json!([]),
                json!({
                    "eyebrow": "Soft Patches",
                    "title": "No cartridge packages",
                    "kv": [],
                }),
                json!({
                    "hasEntry": false,
                    "eyebrow": "CARTRIDGE PACKAGES · APPLIED BOTTOM TO TOP",
                    "title": "No patched cartridge packages",
                    "outputLabel": "Open any cartridge package to attach .ips, .bps, or .ups soft patches",
                    "outputMeta": "",
                    "hasPatches": false,
                    "baseFocused": false,
                    "baseIndex": 0,
                    "basePath": "",
                    "baseBadge": "",
                    "baseCheck": "",
                    "identityText": "Original",
                    "canRemove": false,
                }),
                "0 of 0".to_owned(),
            ),
        };

        let layers_actions = [
            json!({ "key": "add-patch", "label": "Add a patch file…", "chip": "X", "steps": false, "stepVal": "", "focused": self.layers_zone == 2 && self.focused_layers_action_idx == 0 }),
            json!({ "key": "remove-patch", "label": "Remove focused patch…", "chip": "Y", "steps": false, "stepVal": "", "focused": self.layers_zone == 2 && self.focused_layers_action_idx == 1 }),
            json!({ "key": "identity", "label": "Scraped as", "chip": "", "steps": true, "stepVal": header_json["identityText"], "focused": self.layers_zone == 2 && self.focused_layers_action_idx == 2 }),
            json!({ "key": "verify", "label": "Verify package & patches", "chip": "A", "steps": false, "stepVal": "", "focused": self.layers_zone == 2 && self.focused_layers_action_idx == 3 }),
        ];

        json!({
            "screen": SCREEN_LAYERS,
            "busy": running,
            "noticeText": self.notice_text,
            "trailTools": "Tools",
            "trailSep": "/",
            "trailPackages": "Packages",
            "trailLayers": "Patch Layers",
            "percentSuffix": "%",
            "layersRailTitle": format!("Patched packages · {}", rail_entries.len()),
            "layersRailHint": "LT / RT",
            "rail": rail,
            "header": header_json,
            "layersSubtitle": "Soft patches (.bps, .ips, .ups) apply in memory on launch. Your cartridge dump is never written.",
            "stack": stack_json,
            "baseCardTitle": "Base cartridge dump (read-only)",
            "layersFootnote": "Reordering re-evaluates checksums against the target image before saving.",
            "detail": inspector_json,
            "actionsCardEyebrow": "Local Patch & Package Actions",
            "layersActions": layers_actions,
            "stepLeftGlyph": "◀",
            "stepRightGlyph": "▶",
            "layersNoteText": "Patches never modify the file in ~. Remove or reorder them anytime; EmuSen rolls back immediately if a chain check fails.",
            "positionText": pos_text,
            "footerHelp": [
                { "button": UiButton::Accept.index(), "pair": -1, "label": "Verify chain", "menu": false, "options": false },
                { "button": UiButton::PageUp.index(), "pair": UiButton::PageDown.index(), "label": "Move patch down / up", "menu": false, "options": false },
                { "button": UiButton::Screensaver.index(), "pair": -1, "label": "Add patch file…", "menu": false, "options": false },
                { "button": UiButton::Search.index(), "pair": -1, "label": "Remove patch…", "menu": false, "options": false },
                { "button": UiButton::First.index(), "pair": UiButton::Last.index(), "label": "Game", "menu": false, "options": false },
                { "button": UiButton::Back.index(), "pair": -1, "label": "Back", "menu": false, "options": false },
            ],
        })
    }

    fn page_projection(&self, running: bool) -> Value {
        let Some(entry) = self.active_page_entry().cloned() else {
            return json!({
                "screen": SCREEN_PAGE,
                "busy": running,
                "noticeText": self.notice_text,
                "trailTools": "Tools",
                "trailSep": "/",
                "trailPackages": "Packages",
                "trailPage": "",
                "percentSuffix": "%",
                "pageTitle": "No package selected",
                "pageSubtitle": "",
                "facts": [],
                "actions": [],
                "positionText": "0 of 0",
                "footerHelp": [
                    { "button": UiButton::Back.index(), "pair": -1, "label": "Back", "menu": false, "options": false },
                ],
            });
        };

        let mode_val = if !entry.packaged {
            "Not packaged"
        } else if entry.mode == "self-contained" {
            "Self-contained"
        } else {
            "Linked"
        };
        let subtitle = if entry.packaged {
            format!(
                "Packages/{}, {} package — {}. Last run: {}.",
                entry.pkg_rel,
                entry.mode,
                entry.status_label().to_ascii_lowercase(),
                entry.last_run
            )
        } else {
            format!("~/{}, ROM in library — ready to package.", entry.game_rel)
        };

        let size_val = if entry.original_bytes > 0 && entry.chd_bytes > 0 {
            format!("{} ({} original)", format_bytes(entry.chd_bytes), format_bytes(entry.original_bytes))
        } else {
            format_bytes(entry.display_bytes())
        };

        let facts = [
            json!({ "label": "Package", "value": mode_val, "attention": false }),
            json!({ "label": "Game", "value": entry.title, "attention": false }),
            json!({ "label": "State", "value": entry.status_label(), "attention": entry.needs_check() }),
            json!({ "label": "Last run", "value": entry.last_run, "attention": false }),
            json!({ "label": "Size", "value": size_val, "attention": false }),
            json!({ "label": "Format", "value": entry.format_label(), "attention": false }),
        ];

        let raw_actions = Self::page_actions_for(&entry);
        let actions_len = raw_actions.len();
        let focus_idx = self.focused_page_action_idx.min(actions_len.saturating_sub(1));
        let actions: Vec<Value> = raw_actions
            .into_iter()
            .enumerate()
            .map(|(i, mut obj)| {
                if let Some(m) = obj.as_object_mut() {
                    m.insert("focused".to_owned(), Value::Bool(i == focus_idx));
                    m.insert("index".to_owned(), Value::from(i));
                }
                obj
            })
            .collect();
        let pos_text = if actions.is_empty() {
            "0 of 0".to_owned()
        } else {
            format!("{} of {}", focus_idx + 1, actions.len())
        };

        json!({
            "screen": SCREEN_PAGE,
            "busy": running,
            "noticeText": self.notice_text,
            "trailTools": "Tools",
            "trailSep": "/",
            "trailPackages": "Packages",
            "trailPage": entry.title,
            "percentSuffix": "%",
            "pageTitle": entry.title,
            "pageSubtitle": subtitle,
            "facts": facts,
            "actions": actions,
            "focusedActionIndex": if actions_len == 0 { -1i32 } else { focus_idx as i32 },
            "positionText": pos_text,
            "footerHelp": [
                { "button": UiButton::Accept.index(), "pair": -1, "label": "Choose", "menu": false, "options": false },
                { "button": UiButton::Back.index(), "pair": -1, "label": "Back", "menu": false, "options": false },
                { "button": UiButton::Menu.index(), "pair": -1, "label": "Apply…", "menu": true, "options": false },
            ],
        })
    }
}

fn short_hex(hex: &str) -> String {
    if hex.len() <= 14 {
        return hex.to_owned();
    }
    format!("{}…{}", &hex[..8], &hex[hex.len() - 4..])
}

pub(crate) fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1000.0;
    const MB: f64 = 1_000_000.0;
    const GB: f64 = 1_000_000_000.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

fn storage_ratios(pkg: u64, rom: u64, free: u64, total: u64) -> (f64, f64, f64) {
    if total == 0 {
        return (0.0, 0.0, 1.0);
    }
    let min_vis = 0.015;
    let mut r_pkg = if pkg > 0 { (pkg as f64 / total as f64).max(min_vis) } else { 0.0 };
    let mut r_rom = if rom > 0 { (rom as f64 / total as f64).max(min_vis) } else { 0.0 };
    let mut r_free = if free > 0 { (free as f64 / total as f64).max(min_vis) } else { 0.0 };
    let sum = r_pkg + r_rom + r_free;
    if sum > 0.0 {
        r_pkg /= sum;
        r_rom /= sum;
        r_free /= sum;
    }
    (r_pkg, r_rom, r_free)
}
