//! Declarative JSON view projection for `CoresEclipse.qml` (status pill, inspector, cards, aside, and footer help).

use super::super::row::{Core, Origin};
use super::super::{words, Cores};
use super::{plain_name, Filter};
use crate::words::{counted, games};
use emusen_kit_core::input::UiButton;
use serde_json::{json, Value};
use std::path::Path;

impl Cores {
    fn status_pill(&self) -> Value {
        if let Some((_, words)) = &self.progress {
            return json!({ "visible": true, "text": words, "error": false });
        }
        if let Some(why) = &self.catalogue_failure {
            return json!({ "visible": true, "text": words::refusal(why), "error": true });
        }
        if let Some(notice) = &self.notice {
            let err = notice.contains("could not") || notice.contains("refused") || notice.contains("did not");
            if err {
                return json!({ "visible": true, "text": notice, "error": true });
            }
        }
        json!({ "visible": false, "text": "", "error": false })
    }

    fn eclipse_core_inspector(&self, console: &str, row: Option<&Core>) -> Value {
        let cname = self.consoles.name(console);
        let fw_folder = self.backend.firmware_folder().unwrap_or_default();
        let system_id = self
            .consoles
            .console_of
            .iter()
            .find(|(_, c)| c.as_str() == console)
            .map(|(s, _)| s.clone())
            .unwrap_or_default();
        let fw_files = if !system_id.is_empty() {
            self.backend.firmware(&system_id).unwrap_or_default()
        } else if let Some(r) = row {
            self.firmware_files(r).unwrap_or_default()
        } else {
            Vec::new()
        };
        let firmware_json: Vec<Value> = fw_files
            .iter()
            .map(|f| {
                let status_label = match f.status.as_str() {
                    "present" | "found" => "Present",
                    "open" | "open_replacement" => "Open replacement",
                    "missing" if f.required => "Missing required",
                    "missing" => "Optional",
                    other if !other.is_empty() => other,
                    _ if f.required => "Missing required",
                    _ => "Optional",
                };
                let ok = matches!(f.status.as_str(), "present" | "found" | "open" | "open_replacement");
                let missing = !ok && f.required;
                json!({
                    "file": f.file,
                    "label": f.label,
                    "required": f.required,
                    "status": status_label,
                    "ok": ok,
                    "missing": missing,
                    "note": f.need,
                })
            })
            .collect();

        let Some(r) = row else {
            return json!({
                "hasCore": false,
                "name": "",
                "key": "",
                "trustBadge": "",
                "trustOk": false,
                "licenceAuthors": "",
                "buildCrc": "",
                "sha256": "",
                "sandboxPerms": "",
                "canVerify": false,
                "hasRollback": false,
                "rollbackBuild": "",
                "canRemove": false,
                "binaryFolder": "",
                "options": [],
                "firmware": firmware_json,
                "firmwareFolder": fw_folder,
                "firmwareEmptyNote": format!("No BIOS files required for {cname}."),
            });
        };

        let info = self.info_of(r);
        let by = if r.authors.is_empty() { "Authors not listed".to_owned() } else { r.authors.join(", ") };
        let licence_authors = if r.licence.is_empty() { by } else { format!("{} · {by}", r.licence) };
        let build = r.build.clone().or_else(|| (!r.version.is_empty()).then(|| r.version.clone())).unwrap_or_else(|| "Built-in".to_owned());
        let crc = info.and_then(|i| i.get("index_crc32").and_then(Value::as_str)).filter(|c| !c.is_empty());
        let build_crc = match crc {
            Some(c) => format!("{build} · CRC32 {c}"),
            None => build,
        };
        let sha_raw = self.hash_of(r).unwrap_or_default();
        let sha_display = if sha_raw.is_empty() {
            "Computed after download".to_owned()
        } else if sha_raw.len() > 24 {
            format!("{}…{}", &sha_raw[..12], &sha_raw[sha_raw.len() - 12..])
        } else {
            sha_raw
        };
        let trust_badge = if r.origin == Origin::Project {
            "Built-in · Verified"
        } else if !r.installed() {
            "Available"
        } else if r.awaits_approval() {
            "Awaiting Approval"
        } else {
            "Approved · Verified"
        };
        let trust_ok = r.origin == Origin::Project || (r.installed() && !r.awaits_approval());
        let sandbox = if r.is_libretro() {
            "Runs inside EmuSen's isolated libretro broker sandbox."
        } else {
            ""
        };
        let rollback = self.kept_build(r).unwrap_or_default();
        let bin_folder = r
            .library
            .as_deref()
            .and_then(|l| Path::new(l).parent())
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();

        let options_json: Vec<Value> = if let Some(engine) = r.engine.as_deref() {
            let schema = self.backend.schema(console, engine);
            schema
                .iter()
                .filter(|s| {
                    s.shown_with.as_ref().is_none_or(|w| {
                        let def = schema.iter().find(|o| o.key == w.key).and_then(|o| o.default.clone());
                        self.backend.setting(console, &w.key).or(def).unwrap_or_default() == w.value
                    })
                })
                .map(|s| {
                    let now = self.backend.setting(console, &s.key).or_else(|| s.default.clone()).unwrap_or_default();
                    let display = super::super::options::shown(s, &now);
                    let is_switch = s.kind == "switch";
                    let is_on = matches!(now.to_ascii_lowercase().as_str(), "true" | "1" | "on" | "yes" | "enabled");
                    let value_pill = if is_switch {
                        if is_on { "On".to_owned() } else { "Off".to_owned() }
                    } else {
                        format!("{display} \u{25C0}\u{25B6}")
                    };
                    json!({
                        "key": s.key,
                        "label": s.label,
                        "kind": s.kind,
                        "isSwitch": is_switch,
                        "isOn": is_on,
                        "value": display,
                        "valuePill": value_pill,
                        "locked": s.locked,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };

        let core_name = plain_name(r);
        json!({
            "hasCore": true,
            "key": r.key,
            "name": core_name,
            "trustBadge": trust_badge,
            "trustOk": trust_ok,
            "licenceAuthors": licence_authors,
            "licenceLine": format!("Licence: {licence_authors}"),
            "buildCrc": build_crc,
            "buildLine": format!("Build: {build_crc}"),
            "sha256": sha_display,
            "shaLine": format!("SHA-256: {sha_display}"),
            "optionsHeading": format!("CORE OPTIONS ({core_name})"),
            "optionsEmptyNote": "Zero custom overrides needed; uses hardware-exact defaults.",
            "sandboxPerms": sandbox,
            "canVerify": r.is_libretro() && r.installed(),
            "hasRollback": r.is_libretro() && r.installed() && !rollback.is_empty(),
            "rollbackBuild": rollback,
            "canRemove": r.is_libretro() && r.installed(),
            "binaryFolder": bin_folder,
            "options": options_json,
            "firmware": firmware_json,
            "firmwareFolder": fw_folder,
            "firmwareEmptyNote": format!("No BIOS files required for {cname}."),
        })
    }

    /// Serialized Eclipse Cores workbench view JSON consumed declaratively by `CoresEclipse.qml`.
    pub fn eclipse_projection(&self) -> Value {
        let current_year = words::current_year();
        let ready_consoles: Vec<&String> = self.order.iter().filter(|c| !self.installed_for(c).is_empty()).collect();
        let remaining_consoles: Vec<&String> = self.order.iter().filter(|c| self.installed_for(c).is_empty()).collect();
        let ready_count = ready_consoles.len();
        let native_count = ready_consoles.iter().filter(|c| self.installed_for(c).iter().any(|r| r.origin == Origin::Project)).count();
        let remaining_count = remaining_consoles.len();
        let updates_count = self.rows.iter().filter(|r| r.state == "update").count();
        let approve_count = self.rows.iter().filter(|r| r.awaits_approval()).count();
        let firmware_count = ready_consoles.iter().filter(|c| self.installed_for(c).iter().any(|r| self.core_needs_firmware_missing(c, r))).count();

        let filters = vec![
            json!({
                "key": "ready",
                "label": format!("All Systems ({ready_count})"),
                "count": ready_count,
                "attention": false,
                "active": !self.eclipse.showing_remaining && self.eclipse.filter == Filter::Ready
            }),
            json!({
                "key": "native",
                "label": format!("EmuSen Native ({native_count})"),
                "count": native_count,
                "attention": false,
                "active": !self.eclipse.showing_remaining && self.eclipse.filter == Filter::Native
            }),
            json!({
                "key": "updates",
                "label": if updates_count > 0 { format!("Updates Ready ({updates_count})") } else { "Updates Ready".to_owned() },
                "count": updates_count,
                "attention": updates_count > 0,
                "active": !self.eclipse.showing_remaining && self.eclipse.filter == Filter::Updates
            }),
            json!({
                "key": "approval",
                "label": if approve_count > 0 { format!("Awaiting Approval ({approve_count})") } else { "Awaiting Approval".to_owned() },
                "count": approve_count,
                "attention": approve_count > 0,
                "active": !self.eclipse.showing_remaining && self.eclipse.filter == Filter::Approval
            }),
            json!({
                "key": "firmware",
                "label": if firmware_count > 0 { format!("BIOS Attention ({firmware_count})") } else { "BIOS Attention".to_owned() },
                "count": firmware_count,
                "attention": firmware_count > 0,
                "active": !self.eclipse.showing_remaining && self.eclipse.filter == Filter::Firmware
            }),
        ];

        let visible_consoles = self.visible_consoles();
        let cards: Vec<Value> = visible_consoles.iter().map(|c| self.eclipse_console_card(c)).collect();

        let focused_console = self
            .eclipse
            .focused_console
            .as_ref()
            .filter(|fc| visible_consoles.iter().any(|c| c == *fc))
            .cloned()
            .or_else(|| visible_consoles.first().cloned());
        let focused_console_index = focused_console
            .as_deref()
            .and_then(|fc| visible_consoles.iter().position(|c| c == fc))
            .map_or(-1, |i| i as i32);

        let (aside, aside_keys, focused_item_meta) = self.eclipse_aside_projection(focused_console.as_deref(), current_year);

        let focused_aside_index = if self.eclipse.focus_zone == "aside" && !aside_keys.is_empty() {
            self.eclipse.focused_core.as_deref().and_then(|fk| aside_keys.iter().position(|k| k == fk)).unwrap_or(0) as i32
        } else {
            -1
        };
        let focused_aside_key = if focused_aside_index >= 0 {
            aside_keys.get(focused_aside_index as usize).cloned().unwrap_or_default()
        } else {
            aside_keys.first().cloned().unwrap_or_default()
        };

        let mut footer_help: Vec<Value> = Vec::new();
        let push_help = |list: &mut Vec<Value>, btn: UiButton, pair: Option<UiButton>, label: &str| {
            list.push(json!({ "button": btn.index() as i32, "label": label, "pair": pair.map_or(-1, |p| p.index() as i32) }));
        };
        match (self.eclipse.focus_zone.as_str(), focused_item_meta) {
            ("aside", Some((is_avail, can_approve, can_update, can_default, can_remove))) => {
                if is_avail {
                    push_help(&mut footer_help, UiButton::Accept, None, "Install…");
                } else if can_approve {
                    push_help(&mut footer_help, UiButton::Accept, None, "Approve…");
                } else if can_update {
                    push_help(&mut footer_help, UiButton::Accept, None, "Update…");
                } else {
                    push_help(&mut footer_help, UiButton::Accept, None, "Core page");
                }
                if can_default {
                    push_help(&mut footer_help, UiButton::Screensaver, None, "Use for console");
                }
                if can_remove {
                    push_help(&mut footer_help, UiButton::Search, None, "Remove…");
                }
            }
            ("top", _) => {
                push_help(&mut footer_help, UiButton::Accept, None, "Select");
                push_help(&mut footer_help, UiButton::Options, None, if self.eclipse.showing_remaining { "Ready consoles" } else { "More consoles" });
            }
            _ => {
                push_help(&mut footer_help, UiButton::Accept, None, "Open console");
                push_help(&mut footer_help, UiButton::Options, None, if self.eclipse.showing_remaining { "Ready consoles" } else { "More consoles" });
            }
        }
        if filters.len() > 1 {
            push_help(&mut footer_help, UiButton::PageUp, Some(UiButton::PageDown), "Filter");
        }
        if updates_count > 0 {
            push_help(&mut footer_help, UiButton::Menu, None, &format!("Update all · {updates_count}"));
        }
        push_help(&mut footer_help, UiButton::Back, None, "Back");

        let view_label = if self.eclipse.showing_remaining {
            format!("Show {}", counted(ready_count, "ready console", "ready consoles"))
        } else {
            format!("Get cores for {} more {}", crate::words::grouped(remaining_count), if remaining_count == 1 { "console" } else { "consoles" })
        };

        let focus_zone_code = match self.eclipse.focus_zone.as_str() {
            "top" => 0,
            "grid" => 1,
            _ => 2,
        };
        let labels = json!({
            "tools": "Tools",
            "slash": "/",
            "cores": "Cores",
            "statusFiltersHeading": "STATUS FILTERS",
            "updateReadyTag": "Update Ready",
            "approveBtn": "Approve\u{2026}",
            "makeDefaultBtn": "Make Default",
            "updateBtn": "Update",
            "installBtn": "Install",
            "detailsHeading": "CORE DETAILS & OPTIONS",
            "verifyHashBtn": "Verify Hash",
            "rollbackBtn": "Roll Back\u{2026}",
            "openFolderBtn": "Open Folder",
            "coreOptionsBtn": "All Options \u{203a}",
            "firmwareHeading": "FIRMWARE / BIOS",
            "checkAgainBtn": "Check Again",
            "installedHeading": "On this machine",
            "emptyInstalled": "No core installed for this console yet.",
            "youHavePrefix": "Installed ",
            "newerPrefix": "Newer ",
            "updatePill": "Update…",
            "defaultPill": "Use for console",
            "removePill": "Remove…",
            "pagePill": "Core page ›",
        });
        json!({
            "readyCount": ready_count,
            "remainingCount": remaining_count,
            "showingRemaining": self.eclipse.showing_remaining,
            "viewLabel": view_label,
            "filters": filters,
            "cards": cards,
            "focusZone": self.eclipse.focus_zone,
            "focusZoneCode": focus_zone_code,
            "focusedTopIndex": self.eclipse.focused_top_index.min(filters.len()),
            "focusedConsole": focused_console.unwrap_or_default(),
            "focusedConsoleIndex": focused_console_index,
            "focusedAsideIndex": focused_aside_index,
            "focusedAsideKey": focused_aside_key,
            "asideKeys": aside_keys,
            "aside": aside,
            "updateAllCount": updates_count,
            "updateAllLabel": format!("Update All ({updates_count})"),
            "consolesHeading": format!("CONSOLES ({})", cards.len()),
            "footerHelp": footer_help,
            "statusPill": self.status_pill(),
            "actionLines": "toggleView Options\nupdateAll Menu\nuseDefault Screensaver\nremoveCore Search\ncorePage Random\nprevFilter PageUp\nnextFilter PageDown\n",
            "labels": labels,
        })
    }

    fn eclipse_console_card(&self, c: &str) -> Value {
        let installed = self.installed_for(c);
        let available = self.available_for(c);
        let count_words = self.count_for(c).map(games);
        let maker = self.maker_of.get(c).map(String::as_str).unwrap_or_default();
        let maker_line = match (maker.is_empty(), count_words) {
            (false, Some(g)) => format!("{maker} · {g}"),
            (false, None) => maker.to_owned(),
            (true, Some(g)) => g,
            (true, None) => String::new(),
        };
        if let Some(primary) = installed.first().copied() {
            let has_approve = installed.iter().any(|r| r.awaits_approval() || r.trust.as_deref() == Some("needs_refresh"));
            let has_update = installed.iter().any(|r| r.state == "update");
            let has_fw = installed.iter().any(|r| self.core_needs_firmware_missing(c, r));
            let (flag, flag_rose) = if has_approve {
                ("To approve", true)
            } else if has_update {
                ("Newer build", true)
            } else if has_fw {
                ("Firmware", false)
            } else {
                ("", false)
            };
            let core_sub = match primary.origin {
                Origin::Project => "EmuSen's own core",
                Origin::Libretro => "Hosted core",
                Origin::Added => "Added by you",
            };
            let others = &installed[1..];
            let other_checkerboard = others.iter().any(|o| o.is_libretro());
            let other_line = match others {
                [] => "The only core installed".to_owned(),
                [o] if o.awaits_approval() => format!("and {}, awaiting your approval", plain_name(o)),
                [o] if o.state == "update" => format!("and {}, which has a newer build", plain_name(o)),
                [o] if self.core_needs_firmware_missing(c, o) => {
                    if o.is_libretro() { "and 1 hosted core that needs your firmware".to_owned() } else { format!("and {} that needs your firmware", plain_name(o)) }
                }
                [o] => if o.is_libretro() { "and 1 hosted core, not in use".to_owned() } else { format!("and {}, not in use", plain_name(o)) },
                many => {
                    if many.iter().any(|o| o.state == "update") {
                        format!("and {} other cores, with a newer build", many.len())
                    } else {
                        format!("and {} other cores, not in use", many.len())
                    }
                }
            };
            let cname = self.consoles.name(c);
            let primary_name = plain_name(primary);
            json!({
                "console": c,
                "name": cname,
                "railTitle": if primary_name.is_empty() { cname.clone() } else { format!("{cname} \u{00B7} {primary_name}") },
                "makerLine": maker_line,
                "flag": flag,
                "flagRose": flag_rose,
                "planet": self.planet_for(primary),
                "coreName": primary_name,
                "coreSubtitle": core_sub,
                "otherCheckerboard": other_checkerboard,
                "otherLine": other_line,
            })
        } else {
            let cname = self.consoles.name(c);
            let names: Vec<String> = available.iter().take(2).map(|r| r.name.clone()).collect();
            let sub = if available.is_empty() {
                "No hosted cores listed".to_owned()
            } else {
                counted(available.len(), "hosted core to get", "hosted cores to get")
            };
            json!({
                "console": c,
                "name": cname,
                "railTitle": format!("{cname} \u{00B7} No core installed"),
                "makerLine": maker_line,
                "flag": "",
                "flagRose": false,
                "planet": -2,
                "coreName": "No core installed",
                "coreSubtitle": sub,
                "otherCheckerboard": !available.is_empty(),
                "otherLine": names.join(", "),
            })
        }
    }

    fn eclipse_aside_projection(&self, focused_console: Option<&str>, current_year: u32) -> (Value, Vec<String>, Option<(bool, bool, bool, bool, bool)>) {
        let Some(c) = focused_console else {
            return (
                json!({
                    "console": "",
                    "eyebrow": "",
                    "heading": if self.eclipse.showing_remaining { "No remaining consoles" } else { "No consoles match" },
                    "defaultCore": "",
                    "consolePlanet": -2,
                    "installed": [],
                    "availableHeading": "",
                    "available": [],
                    "note": "",
                    "footerSummary": "",
                    "inspector": self.eclipse_core_inspector("", None),
                }),
                Vec::new(),
                None,
            );
        };
        let installed = self.installed_for(c);
        let available = self.available_for(c);
        let maker = self.maker_of.get(c).map(String::as_str).unwrap_or_default();
        let count_words = self.count_for(c).map(games);
        let eyebrow = match (maker.is_empty(), count_words) {
            (false, Some(g)) => format!("{maker} · {g}"),
            (false, None) => maker.to_owned(),
            (true, Some(g)) => g,
            (true, None) => String::new(),
        };
        let installed_json: Vec<Value> = installed
            .iter()
            .enumerate()
            .map(|(idx, r)| {
                let is_def = self.is_default_on(c, r);
                let approves = r.awaits_approval();
                let has_update = r.state == "update";
                let running_words = self.running_on(r).map(|_| self.progress.as_ref().map(|p| p.1.clone()).unwrap_or_else(|| "Working…".to_owned()));
                let sub = if let Some(w) = running_words {
                    w
                } else if approves {
                    match r.origin {
                        Origin::Added => "Added by you · awaiting your approval".to_owned(),
                        _ => "Hosted core · awaiting your approval".to_owned(),
                    }
                } else if r.trust.as_deref() == Some("needs_refresh") {
                    "Hosted core · needs refresh".to_owned()
                } else {
                    match r.origin {
                        Origin::Project => "EmuSen's own core · up to date".to_owned(),
                        Origin::Libretro => "Hosted core from libretro".to_owned(),
                        Origin::Added => "Added by you".to_owned(),
                    }
                };
                let (badge, badge_rose) = if is_def {
                    ("Plays this console", false)
                } else if approves {
                    ("To approve", true)
                } else {
                    ("", false)
                };
                let you_have = r.build.as_deref().and_then(|b| words::short_month_day_in(b, current_year)).or_else(|| r.build.clone()).unwrap_or_default();
                let newer = r.offered.as_deref().and_then(|o| words::short_month_day_in(o, current_year)).or_else(|| r.offered.clone()).unwrap_or_default();
                let newer_size = r.size.filter(|&n| n > 0).map(|n| format!(" · {}", words::size(n))).unwrap_or_default();
                let can_default = r.engine.is_some() && !approves && !is_def && !r.consoles.is_empty();
                let can_remove = r.is_libretro();
                let can_approve = approves && self.hash_of(r).is_some();
                json!({
                    "key": r.key,
                    "name": plain_name(r),
                    "nameObjectName": format!("asideCoreName.{idx}"),
                    "subObjectName": format!("asideCoreKind.{idx}"),
                    "sizeObjectName": "",
                    "planet": self.planet_for(r),
                    "subtitle": sub,
                    "badge": badge,
                    "badgeRose": badge_rose,
                    "hasUpdate": has_update,
                    "youHaveDate": you_have,
                    "newerDate": newer,
                    "newerSize": newer_size,
                    "canApprove": can_approve,
                    "canUpdate": has_update && r.is_libretro(),
                    "canDefault": can_default,
                    "canRemove": can_remove,
                })
            })
            .collect();
        let available_json: Vec<Value> = available
            .iter()
            .enumerate()
            .map(|(idx, r)| {
                let desc = r.description.clone().filter(|d| !d.is_empty()).unwrap_or_else(|| "Hosted core from libretro".to_owned());
                let size = r.size.filter(|&n| n > 0).map(words::size).unwrap_or_default();
                json!({
                    "key": r.key,
                    "name": r.name,
                    "nameObjectName": format!("asideAvailName.{idx}"),
                    "subObjectName": format!("asideAvailDesc.{idx}"),
                    "sizeObjectName": format!("asideAvailSize.{idx}"),
                    "description": desc,
                    "size": size,
                })
            })
            .collect();
        let mut keys: Vec<String> = installed.iter().map(|r| r.key.clone()).collect();
        keys.extend(available.iter().map(|r| r.key.clone()));
        let cname = self.consoles.name(c);
        let selected_idx = self
            .eclipse
            .focused_core
            .as_deref()
            .and_then(|fk| keys.iter().position(|k| k == fk))
            .unwrap_or(0);
        let summary = if keys.is_empty() {
            cname.clone()
        } else {
            format!("{cname} · {} of {}", selected_idx + 1, keys.len())
        };
        let inst_heading = format!("On this machine · {}", installed.len());
        let avail_heading = if available.is_empty() {
            String::new()
        } else {
            format!("More from libretro · {} available", available.len())
        };
        let note = if available.is_empty() && !installed.iter().any(|r| r.is_libretro()) {
            String::new()
        } else {
            "Hosted cores run in an isolated broker process and ask for your approval before their first game.".to_owned()
        };
        let selected_row = if selected_idx < installed.len() {
            Some(installed[selected_idx])
        } else if selected_idx < keys.len() {
            Some(available[selected_idx - installed.len()])
        } else {
            None
        };
        let default_core = installed.first().map(|r| plain_name(r)).unwrap_or_else(|| "None".to_owned());
        let console_planet = installed.first().map(|r| self.planet_for(r)).unwrap_or(-2);
        let inspector = self.eclipse_core_inspector(c, selected_row);
        let meta = if selected_idx < installed.len() {
            let r = installed[selected_idx];
            Some((
                false,
                r.awaits_approval() && self.hash_of(r).is_some(),
                r.state == "update" && r.is_libretro(),
                r.engine.is_some() && !r.awaits_approval() && !self.is_default_on(c, r) && !r.consoles.is_empty(),
                r.is_libretro(),
            ))
        } else if selected_idx < keys.len() {
            Some((true, false, false, false, false))
        } else {
            None
        };
        let heading_cores = format!("{cname} Cores");
        let active_default_line = if eyebrow.is_empty() {
            format!("Active Default: {default_core}")
        } else {
            format!("Active Default: {default_core} \u{00B7} {eyebrow}")
        };
        (
            json!({
                "console": c,
                "eyebrow": eyebrow,
                "heading": cname,
                "headingCores": heading_cores,
                "activeDefaultLine": active_default_line,
                "defaultCore": default_core,
                "consolePlanet": console_planet,
                "installedHeading": inst_heading,
                "installed": installed_json,
                "availableHeading": avail_heading,
                "available": available_json,
                "note": note,
                "footerSummary": summary,
                "inspector": inspector,
            }),
            keys,
            meta,
        )
    }
}
