//! Library Manager metadata loading, rom-check/rom-dups event ingestion, and finding row synthesis.

use super::{check_name, full_in, native_engine_orb, relative_in, CheckedFile, DumpMember, EclipseLibrary, FindingKind, LibraryFindingRow, ScrapedEntry, SortBy};
use crate::library::{console_name, LibrarySource};
use crate::tools::eclipse_console_lookup;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

impl EclipseLibrary {
    pub fn reload_metadata(&mut self) {
        if self.active_filter.is_empty() {
            self.active_filter = "all".to_owned();
        }
        let Some(client) = self.client.as_ref() else { return };
        self.consoles = eclipse_console_lookup(client);
        self.console_orbs.clear();
        for sys in client.systems().unwrap_or_default() {
            if let Some(orb) = sys.engines.first().and_then(|e| native_engine_orb(e)) {
                self.console_orbs.insert(console_name(&sys), orb);
            }
        }
        let games = client.games().unwrap_or_default();
        if self.total_files == 0 {
            self.total_files = games.len();
        }
        let mut system_for_rel: HashMap<String, String> = HashMap::new();
        if let Some(root) = &self.library_root {
            for g in &games {
                if let (Some(rel), Some(sys)) = (relative_in(root, &g.path), g.system.as_deref()) {
                    let name = self.consoles.get(sys).cloned().unwrap_or_else(|| sys.to_owned());
                    system_for_rel.insert(rel, name);
                }
            }
        }
        for (rel, name) in system_for_rel {
            self.consoles.entry(rel).or_insert(name);
        }

        let edits = client.library.get(&json!({ "what": "all_edits" })).unwrap_or(Value::Null);
        let mut hidden = BTreeSet::new();
        if let Some(obj) = edits.as_object() {
            for (path, fields) in obj {
                if crate::edits::flag(fields, crate::edits::HIDDEN) {
                    hidden.insert(path.clone());
                }
            }
        }
        self.hidden_paths = hidden;

        self.claimants.clear();
        if let Ok(scan) = client.scan_request() {
            if let Some(pkg_dir) = scan.packages.as_deref() {
                let roots = emusen_platform_client::packages::Roots {
                    packages: pkg_dir,
                    library: scan.roots.first().map(String::as_str),
                    compressed: scan.compressed.as_deref().unwrap_or(""),
                };
                if let Ok(index) = client.platform.package_index(roots) {
                    for pkg in index.get("packages").and_then(Value::as_array).into_iter().flatten() {
                        let folder = pkg.get("folder").and_then(Value::as_str).unwrap_or("");
                        let stem = Path::new(folder).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| folder.to_owned());
                        for claim in pkg.get("claims").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
                            self.claimants.insert(claim.to_owned(), stem.clone());
                        }
                    }
                }
            }
        }

        let found = client.scraper().and_then(|s| s.get(&json!({ "what": "found" })).ok()).unwrap_or(Value::Null);
        let mut scraped = Vec::new();
        if let (Some(root), Some(obj)) = (self.library_root.as_deref(), found.as_object()) {
            for (path, rec) in obj {
                let Some(rel) = relative_in(root, path) else { continue };
                if !Path::new(path).exists() {
                    continue;
                }
                let state = rec.get("state").and_then(Value::as_str).unwrap_or("");
                let recognised = state == "found";
                let game_id = rec.get("game_id").and_then(Value::as_i64);
                let name = rec.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
                let md5 = rec.get("md5").and_then(Value::as_str).unwrap_or("").to_owned();
                let bytes = rec.get("bytes").and_then(Value::as_u64).unwrap_or(0);
                let system = rel.split('/').next().unwrap_or("").to_owned();
                scraped.push(ScrapedEntry { path: path.clone(), rel, system, name, md5, bytes, recognised, game_id });
            }
        }
        self.scraped_files = scraped;
        self.rebuild_rows();
    }

    pub fn ingest_event(&mut self, job_key: &str, event: &Value) {
        let kind = event.get("event").and_then(Value::as_str).unwrap_or("");
        match (job_key, kind) {
            ("check", "start") => {
                self.broken_files.clear();
                if let Some(files) = event.get("files").and_then(Value::as_u64) {
                    self.total_files = files as usize;
                }
            }
            ("check", "file") => {
                if event.get("state").and_then(Value::as_str) == Some("failed") {
                    let source = event.get("source").and_then(Value::as_str).unwrap_or("").to_owned();
                    let sys = event.get("system").and_then(Value::as_str).unwrap_or("").to_owned();
                    let checks = event
                        .get("failed")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .map(|f| (f.get("check").and_then(Value::as_str).unwrap_or("").to_owned(), f.get("words").and_then(Value::as_str).unwrap_or("").to_owned()))
                        .collect();
                    if !source.is_empty() {
                        self.broken_files.push(CheckedFile { source, system: sys, checks });
                    }
                }
            }
            ("check", "end") => {
                self.checked_once = true;
                self.rebuild_rows();
            }
            ("dups", "start") => self.dump_groups.clear(),
            ("dups", "group") => {
                let members: Vec<DumpMember> = event
                    .get("members")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|m| {
                        let source = m.get("name").and_then(Value::as_str)?.to_owned();
                        if source.is_empty() {
                            return None;
                        }
                        let size = m.get("size").and_then(Value::as_u64).unwrap_or(0);
                        let package = m.get("package").and_then(Value::as_str).map(str::to_owned);
                        Some(DumpMember { source, size, package })
                    })
                    .collect();
                if !members.is_empty() {
                    self.dump_groups.push(members);
                }
            }
            ("dups", "end") => {
                self.checked_once = true;
                self.rebuild_rows();
            }
            _ => {}
        }
    }

    fn console_for(&self, rel: &str, sys_id: &str) -> String {
        if !sys_id.is_empty() {
            if let Some(c) = self.consoles.get(sys_id) {
                return c.clone();
            }
        }
        if let Some(c) = self.consoles.get(rel) {
            return c.clone();
        }
        let folder = rel.split('/').next().unwrap_or("");
        self.consoles.get(folder).cloned().unwrap_or_else(|| folder.to_owned())
    }

    pub fn rebuild_rows(&mut self) {
        let root = self.library_root.as_deref();
        let mut out = Vec::new();
        let mut dump_of: HashMap<String, usize> = HashMap::new();
        let mut with_finding: BTreeSet<String> = BTreeSet::new();

        let mut dump_group = 0usize;
        for group in &self.dump_groups {
            let mut seen_key = BTreeSet::new();
            let mut unique: Vec<&DumpMember> = Vec::new();
            for m in group {
                let k = m.package.clone().unwrap_or_else(|| format!("file:{}", m.source));
                if seen_key.insert(k) {
                    unique.push(m);
                }
            }
            if unique.len() < 2 {
                continue;
            }
            dump_group += 1;
            for m in group {
                dump_of.insert(m.source.clone(), dump_group);
            }
            for m in &unique {
                let full = full_in(root, &m.source);
                let filename = Path::new(&m.source).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| m.source.clone());
                let others: Vec<String> = unique.iter().filter(|o| o.source != m.source).map(|o| o.source.clone()).collect();
                let finding_text = if others.len() == 1 {
                    "Same dump as 1 other file".to_owned()
                } else {
                    format!("Same dump as {} other files", others.len())
                };
                with_finding.insert(full.clone());
                out.push(LibraryFindingRow {
                    row_key: format!("dump:{dump_group}:{}", m.source),
                    kind: FindingKind::SameDump,
                    source: m.source.clone(),
                    full_path: full.clone(),
                    filename,
                    console: self.console_for(&m.source, ""),
                    finding_text,
                    group_text: format!("Dump {dump_group}"),
                    size: m.size,
                    hidden: self.hidden_paths.contains(&full),
                    others,
                });
            }
        }

        let mut by_game: BTreeMap<i64, Vec<&ScrapedEntry>> = BTreeMap::new();
        for s in &self.scraped_files {
            if s.recognised {
                if let Some(id) = s.game_id {
                    by_game.entry(id).or_default().push(s);
                }
            }
        }
        let mut game_group = 0usize;
        for (_gid, mut entries) in by_game {
            entries.sort_by(|a, b| a.rel.cmp(&b.rel));
            let mut seen = BTreeSet::new();
            let mut files: Vec<&ScrapedEntry> = Vec::new();
            for e in entries {
                let k = self.claimants.get(&e.path).map(|p| format!("pkg:{p}")).unwrap_or_else(|| format!("file:{}", e.rel));
                if seen.insert(k) {
                    files.push(e);
                }
            }
            let distinct_dumps: BTreeSet<String> = files
                .iter()
                .map(|s| {
                    self.claimants
                        .get(&s.path)
                        .map(|p| format!("pkg:{p}"))
                        .or_else(|| dump_of.get(&s.rel).map(|d| format!("dump:{d}")))
                        .unwrap_or_else(|| format!("{}:{}", s.md5, s.bytes))
                })
                .collect();
            if distinct_dumps.len() < 2 {
                continue;
            }
            game_group += 1;
            for s in &files {
                let filename = Path::new(&s.rel).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| s.rel.clone());
                let others: Vec<String> = files.iter().filter(|o| o.rel != s.rel).map(|o| o.rel.clone()).collect();
                let prefix = if others.len() == 1 {
                    "Same game as 1 other file".to_owned()
                } else {
                    format!("Same game as {} other files", others.len())
                };
                let finding_text = if s.name.is_empty() { prefix } else { format!("{prefix} ({})", s.name) };
                with_finding.insert(s.path.clone());
                out.push(LibraryFindingRow {
                    row_key: format!("game:{game_group}:{}", s.rel),
                    kind: FindingKind::SameGame,
                    source: s.rel.clone(),
                    full_path: s.path.clone(),
                    filename,
                    console: self.console_for(&s.rel, &s.system),
                    finding_text,
                    group_text: format!("Game {game_group}"),
                    size: s.bytes,
                    hidden: self.hidden_paths.contains(&s.path),
                    others,
                });
            }
        }

        for b in &self.broken_files {
            let full = full_in(root, &b.source);
            let filename = Path::new(&b.source).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| b.source.clone());
            let size = std::fs::metadata(&full).map(|m| m.len()).unwrap_or(0);
            let finding_text = if let Some((chk, words)) = b.checks.first() {
                format!("{}: {words}", check_name(chk))
            } else {
                "A check failed".to_owned()
            };
            with_finding.insert(full.clone());
            out.push(LibraryFindingRow {
                row_key: format!("broken:{}", b.source),
                kind: FindingKind::Broken,
                source: b.source.clone(),
                full_path: full.clone(),
                filename,
                console: self.console_for(&b.source, &b.system),
                finding_text,
                group_text: String::new(),
                size,
                hidden: self.hidden_paths.contains(&full),
                others: Vec::new(),
            });
        }

        let mut unrec: Vec<&ScrapedEntry> = self.scraped_files.iter().filter(|s| !s.recognised).collect();
        unrec.sort_by(|a, b| a.rel.cmp(&b.rel));
        for s in unrec {
            let filename = Path::new(&s.rel).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| s.rel.clone());
            with_finding.insert(s.path.clone());
            out.push(LibraryFindingRow {
                row_key: format!("unrec:{}", s.rel),
                kind: FindingKind::Unrecognised,
                source: s.rel.clone(),
                full_path: s.path.clone(),
                filename,
                console: self.console_for(&s.rel, &s.system),
                finding_text: "Not recognised by ScreenScraper (a hint, not a fault)".to_owned(),
                group_text: String::new(),
                size: s.bytes,
                hidden: self.hidden_paths.contains(&s.path),
                others: Vec::new(),
            });
        }

        for hidden_path in &self.hidden_paths {
            if with_finding.contains(hidden_path) {
                continue;
            }
            let rel = root.and_then(|r| relative_in(r, hidden_path)).unwrap_or_else(|| hidden_path.clone());
            let filename = Path::new(&rel).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| rel.clone());
            let size = std::fs::metadata(hidden_path).map(|m| m.len()).unwrap_or(0);
            out.push(LibraryFindingRow {
                row_key: format!("hidden:{rel}"),
                kind: FindingKind::HiddenOnly,
                source: rel.clone(),
                full_path: hidden_path.clone(),
                filename,
                console: self.console_for(&rel, ""),
                finding_text: "Hidden from the library".to_owned(),
                group_text: String::new(),
                size,
                hidden: true,
                others: Vec::new(),
            });
        }

        match self.sort_by {
            SortBy::Finding => {}
            SortBy::Name => out.sort_by(|a, b| a.filename.to_lowercase().cmp(&b.filename.to_lowercase())),
            SortBy::Console => out.sort_by(|a, b| a.console.to_lowercase().cmp(&b.console.to_lowercase()).then(a.filename.cmp(&b.filename))),
            SortBy::Size => out.sort_by(|a, b| b.size.cmp(&a.size)),
        }
        self.rows = out;
        self.ensure_focus();
    }
}
