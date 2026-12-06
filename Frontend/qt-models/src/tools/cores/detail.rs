//! Core inspection panes, approval prompts, options/firmware subpage rows, and rollback metadata.

use super::approval::Asking;
use super::row::{Core, Origin};
use super::{host_of, options, tested, text, words, Cores, ENGINE_KEY, OPEN_FOLDER, OPTION};
use crate::card::{Pane as CardPane, Row as CardRow};
use crate::firmware::{self, Have};
use crate::tools::{Tone, Words};
use serde_json::Value;

impl Cores {
    /// The approval's words for a row (EmuSen_Interface.md §15.6).
    pub(super) fn asking(&self, row: &Core, sha256: String) -> Asking {
        let info = self.info_of(row);
        let file = if row.is_libretro() {
            format!("{}_libretro", row.stem.clone().unwrap_or_default())
        } else {
            row.library.as_deref().and_then(|l| std::path::Path::new(l).file_name()).map(|f| f.to_string_lossy().into_owned()).unwrap_or_else(|| row.name.clone())
        };
        let from = info.and_then(|i| text(i, "from")).and_then(|u| host_of(&u)).or_else(|| row.is_libretro().then(|| "buildbot.libretro.com".to_owned()));
        let when = info.and_then(|i| text(i, "fetched")).map(|f| words::long_day(&f).map_or(f, |d| format!("on {d}")));
        Asking {
            name: row.name.clone(),
            file,
            authors: row.authors.clone(),
            licence: row.licence.clone(),
            consoles: row.console_names.clone(),
            sha256,
            downloaded: row.is_libretro(),
            from,
            when,
            tested: info.and_then(tested),
        }
    }

    /// Cached firmware status for the row's first console (`None` for a row with no console).
    fn have_firmware(&self, row: &Core) -> Option<Result<Have, String>> {
        let first = row.consoles.first()?;
        let system = row.systems.iter().find(|s| self.consoles.console_of.get(*s) == Some(first)).or(row.systems.first())?;
        if let Some(known) = self.have_firmware.borrow().get(system) {
            return Some(known.clone());
        }
        let have = self.backend.firmware(system).map(|files| firmware::have(&files));
        self.have_firmware.borrow_mut().insert(system.clone(), have.clone());
        Some(have)
    }

    /// Why a core that could run its console is not its engine, and what makes it one.
    fn not_the_engine(&self, row: &Core) -> Option<String> {
        if row.is_default || row.awaits_approval() {
            return None;
        }
        let (engine, console) = (row.engine.as_ref()?, row.consoles.first()?);
        let first = self.engines_of.get(console).and_then(|e| e.first()).cloned();
        let current = self.backend.setting(console, ENGINE_KEY).or(first)?;
        if &current == engine {
            return None;
        }
        let other = self.rows.iter().find(|r| r.engine.as_ref() == Some(&current)).map_or(current.clone(), |r| r.name.clone());
        let development = if row.development { " while it is under development" } else { "" };
        Some(format!("Not the {}'s engine{development}: {other} is. A makes {} the engine instead.", self.consoles.name(console), row.name))
    }

    pub(super) fn overview(&self) -> String {
        if let Some(notice) = &self.notice {
            return notice.clone();
        }
        let built = self.rows.iter().filter(|r| r.origin == Origin::Project).count();
        let libretro = self.rows.iter().filter(|r| r.is_libretro()).count();
        let installed = self.rows.iter().filter(|r| r.is_libretro() && r.installed()).count();
        let fetched = self.catalogue.as_ref().map_or("libretro's catalogue has not been read yet".to_owned(), |c| format!("libretro's catalogue was read on {c}"));
        format!("{built} cores ship with EmuSen. {libretro} libretro cores are listed, {installed} of them installed; {fetched}.")
    }

    /// The pane: the core in sentences, nothing raw, each fact once (EmuSen_Interface.md §15.4).
    pub(super) fn detail(&self, row: &Core) -> Vec<Words> {
        let mut said = Vec::new();
        let info = self.info_of(row);
        if matches!(self.running_on(row).map(|s| s.doing), Some("Installing" | "Updating")) {
            return self.job_lines(row);
        }
        let runs = if row.consoles.is_empty() { "games of no console EmuSen knows".to_owned() } else { format!("{} games", row.console_names.join(" and ")) };
        said.push(Words::text(match row.origin {
            Origin::Libretro => format!("Runs {runs} through EmuSen's libretro host, in a sandbox of its own."),
            Origin::Project => format!("Runs {runs}. Built into EmuSen and updated with it, so there is nothing to install or approve."),
            Origin::Added => format!("Runs {runs}, from a file of your own."),
        }));
        let by = if row.authors.is_empty() { "By authors not said".to_owned() } else { format!("By {}", row.authors.join(", ")) };
        let licence = if row.licence.is_empty() { ", licence not said".to_owned() } else { format!(", under the {}", row.licence) };
        let build = match (row.version.is_empty(), row.is_libretro()) {
            (true, _) => String::new(),
            (false, true) => {
                let last = row.version.split(' ').next_back().unwrap_or_default();
                words::long_day(last).map_or_else(|| format!(" Build {}", row.version), |d| format!(" Nightly build of {d}"))
            }
            (false, false) => format!(" Version {}", row.version),
        };
        let size = row.size.filter(|n| *n > 0).map(|n| format!(", {}", words::size(n))).unwrap_or_default();
        let fetched = info.and_then(|i| text(i, "fetched")).map(|w| format!(", downloaded {w}")).unwrap_or_default();
        let end = if build.len() + size.len() + fetched.len() > 0 { "." } else { "" };
        said.push(Words::text(format!("{by}{licence}.{build}{size}{fetched}{end}")));
        let before = said.len();
        let listed = self.firmware_listed(row);
        for f in &listed {
            let optional = if f.get("optional").and_then(Value::as_bool).unwrap_or(false) { " (optional)" } else { "" };
            let desc = text(f, "desc").unwrap_or_else(|| "firmware".to_owned());
            said.push(Words::text(format!("Needs {} of your own{optional}, which EmuSen never downloads.", words::article(&desc))));
        }
        if let (true, Some(need), Some(kind)) = (listed.is_empty(), row.firmware.as_deref(), row.consoles.first().and_then(|c| self.firmware_of.get(c))) {
            said.push(Words::text(if need == "required" {
                format!("Needs {} of your own, which EmuSen never downloads.", words::article(kind))
            } else {
                format!("Can use {} of your own, which EmuSen never downloads; it runs without one.", words::article(kind))
            }));
        }
        if said.len() > before {
            match self.have_firmware(row) {
                Some(Ok(Have::Found)) => said.push(Words::new("✓ You have one.", Tone::Success)),
                Some(Ok(Have::Missing)) => said.push(Words::new("⚠ None found yet. Firmware, under X, says where it goes.", Tone::Attention)),
                Some(Err(why)) => said.push(Words::new(format!("⚠ EmuSen's runtime could not say whether you have one: {why}. Firmware, under X, says more."), Tone::Attention)),
                _ => {}
            }
        }
        if row.awaits_approval() {
            said.push(Words::new("⚠ Waiting for your approval. Nothing downloaded runs until you approve it.", Tone::Attention));
        } else if row.trust.as_deref() == Some("needs_refresh") {
            said.push(Words::new("⚠ EmuSen's copies beside it are older than this build: Verify refreshes them.", Tone::Attention));
        } else if matches!(row.state.as_str(), "unsupported" | "not_read") {
            let why = row.reason.as_ref().map(|w| format!(": {w}")).unwrap_or_default();
            said.push(Words::new(format!("Not supported{why}."), Tone::Muted));
        } else if row.is_libretro() && row.installed() && self.hash_of(row).is_some() {
            said.push(Words::new("✓ Approved, held to its hash.", Tone::Success));
        } else if row.is_libretro() && !row.installed() {
            said.push(Words::new("Its SHA-256 is known once it is downloaded; nothing downloaded runs until you approve it.", Tone::Muted));
        }
        if let Some(t) = info.and_then(tested) {
            said.push(Words::new(t, Tone::Muted));
        }
        if row.is_default && !row.consoles.is_empty() {
            let console = &row.console_names[0];
            said.push(Words::text(format!("● The {console}'s engine: every {console} game opens on it unless the game's own options choose another.")));
        } else if row.state == "update" {
            said.push(Words::text("A newer build is offered; the build installed now is kept for Roll Back."));
        } else if let Some(instead) = self.not_the_engine(row) {
            said.push(Words::text(instead));
        }
        if let Some(previous) = info.and_then(|i| i.get("previous")) {
            said.push(Words::text(format!("The build of {} is kept for Roll Back.", text(previous, "build").unwrap_or_default())));
        }
        if row.is_libretro() && row.engine.is_none() && row.installed() && !row.awaits_approval() {
            said.push(Words::new("It becomes a choice for its consoles once EmuSen's runtime lists it.", Tone::Muted));
        }
        if let Some(outcome) = self.outcomes.get(&row.key).filter(|o| !o.is_empty()) {
            let tone = if outcome.starts_with("refused") { Tone::Error } else { Tone::Muted };
            said.push(Words::new(format!("{}.", words::capital(outcome)), tone));
        }
        said
    }

    /// While a core is fetched, the steps in the order the tool checks them, each ticked as its event arrives (§15.4 7).
    fn job_lines(&self, row: &Core) -> Vec<Words> {
        let host = self.from.clone().unwrap_or_else(|| "buildbot.libretro.com".to_owned());
        let last = row.version.split(' ').next_back().unwrap_or_default();
        let day = words::long_day(last).map_or_else(|| "its build".to_owned(), |d| format!("the nightly build of {d}"));
        let total = if self.total > 0 { format!(", {}", words::size(self.total)) } else { String::new() };
        let step = |words: String, done: bool| if done { Words::new(format!("✓ {words}"), Tone::Success) } else { Words::new(format!("· {words}"), Tone::Muted) };
        let transport = self.checks.contains("transport");
        let download = if transport {
            step(format!("Downloaded, {}", words::size(self.total)), true)
        } else {
            let of = if self.total > 0 { format!(" of {}", words::size(self.total)) } else { String::new() };
            Words::text(format!("↓ Download · {}{of}", words::size(self.bytes)))
        };
        vec![
            Words::text(format!("Downloading {day} from {host}{total}.")),
            // A byte arrives only over the checked connection, so the first one says it is made.
            step(format!("Secure connection to {host}"), self.bytes > 0 || transport),
            download,
            step("Checksum, one file of the right name, its size".to_owned(), self.checks.contains("members")),
            step("Built for this machine".to_owned(), self.checks.contains("architecture")),
            step("SHA-256 recorded".to_owned(), self.checks.contains("sha256")),
            Words::text("Then it waits for your approval: nothing downloaded runs until you approve it."),
        ]
    }

    /// The Details page: every fact as the tool holds it (EmuSen_Interface.md §15.5), one row per fact.
    pub(super) fn details(&self, row: &Core) -> Vec<CardRow> {
        let mut facts: Vec<(&str, String)> = Vec::new();
        if let Some(listed) = &row.listed_as {
            facts.push(("Listed by libretro as", listed.clone()));
        }
        if let Some(stem) = &row.stem {
            facts.push(("File stem", stem.clone()));
        }
        if let Some(engine) = &row.engine {
            let label = if self.eclipse.enabled { "Core" } else { "Engine" };
            let shown = if self.eclipse.enabled && row.origin == Origin::Project { crate::library::without_port_mark(engine).to_owned() } else { engine.clone() };
            facts.push((label, shown));
        }
        if let Some(library) = &row.library {
            facts.push(("Library", library.clone()));
        }
        if let Some(info) = self.info_of(row) {
            if let Some(from) = text(info, "from") {
                let shown_from = if self.eclipse.enabled && row.is_libretro() { host_of(&from).unwrap_or(from) } else { from };
                let crc = text(info, "index_crc32").filter(|c| !c.is_empty());
                let val = if self.eclipse.enabled {
                    crc.map_or_else(|| shown_from.clone(), |c| format!("{shown_from}, index CRC-32 {c}"))
                } else {
                    format!("{shown_from}, index CRC-32 {}", crc.unwrap_or_default())
                };
                facts.push(("From", val));
            }
            if let Some(fetched) = text(info, "fetched") {
                facts.push(("Downloaded", fetched));
            }
            for f in self.firmware_listed(row) {
                let need = if f.get("optional").and_then(Value::as_bool).unwrap_or(false) { "optional" } else { "required" };
                facts.push(("Firmware", format!("{} at {}, {need}", text(&f, "desc").unwrap_or_default(), text(&f, "path").unwrap_or_default())));
            }
            let notes: Vec<String> = info.get("notes").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect()).unwrap_or_default();
            if !notes.is_empty() {
                facts.push(("Notes", notes.join(" · ")));
            }
            let asks: Vec<String> = info.get("permissions").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect()).unwrap_or_default();
            if !asks.is_empty() {
                facts.push(("Asks for", asks.join(", ")));
            }
        }
        if let Some(sha) = self.hash_of(row) {
            let waiting = if row.awaits_approval() { " · not yet approved" } else { "" };
            facts.push(("SHA-256", format!("{}{waiting}", words::grouped(&sha).replace('\n', " "))));
        }
        if let Some(trust) = &row.trust {
            facts.push(("Trust", trust.clone()));
        }
        facts.into_iter().enumerate().map(|(at, (label, said))| CardRow::new(&format!("detail.{at}"), label).pane(CardPane::said(&said, ""))).collect()
    }

    /// The engine's options for the row's first console, from the runtime's schema, each in its stored value.
    pub(super) fn options(&self, row: &Core) -> Vec<CardRow> {
        let (Some(console), Some(engine)) = (row.consoles.first(), row.engine.as_deref()) else { return Vec::new() };
        let schema = self.backend.schema(console, engine);
        let value = |key: &str, default: &Option<String>| self.backend.setting(console, key).or_else(|| default.clone()).unwrap_or_default();
        options::rows(&schema, &value, OPTION)
    }

    /// The firmware of the row's first console, as the runtime finds it; its words where it cannot say.
    pub(super) fn firmware_files(&self, row: &Core) -> Result<Vec<emusen_crystal_client::shapes::FirmwareFile>, String> {
        let Some(first) = row.consoles.first() else { return Ok(Vec::new()) };
        let system = row.systems.iter().find(|s| self.consoles.console_of.get(*s) == Some(first)).or(row.systems.first());
        system.map_or(Ok(Vec::new()), |s| self.backend.firmware(s))
    }

    /// Firmware needs rows matching Settings' Firmware page (`firmware.rs`, EmuSen_Interface.md §18.10) plus Open Folder.
    pub(super) fn firmware_rows(&self, row: &Core) -> Vec<CardRow> {
        let folder = self.backend.firmware_folder();
        let shown = folder.clone().unwrap_or_else(|| "the firmware folder".to_owned());
        let console = row.consoles.first().cloned().unwrap_or_default();
        let system = row.systems.iter().find(|s| self.consoles.console_of.get(*s) == Some(&console)).or(row.systems.first()).cloned().unwrap_or_default();
        let (files, unread) = match self.firmware_files(row) {
            Ok(files) => (files, None),
            Err(e) => (Vec::new(), Some(e)),
        };
        let files: Vec<_> = files.into_iter().map(|f| (system.clone(), f)).collect();
        let all = self.starts_empty.contains(&console);
        let mut rows: Vec<CardRow> = firmware::needs(&files, self.firmware_of.get(&console).map(String::as_str))
            .iter()
            .enumerate()
            .map(|(at, need)| {
                let mut lines: Vec<(String, String)> = need
                    .found()
                    .map(|_| (format!("Your own: {}", need.recognised()), "Recognised by its content.".to_owned()))
                    .into_iter()
                    .collect();
                lines.extend(need.files.iter().map(|f| (format!("{} · {}", f.file, if f.required { "Required" } else { "Optional" }), f.need.clone())));
                lines.push((format!("Put it in {shown}."), "EmuSen recognises it by its content and never downloads it.".to_owned()));
                CardRow::new(&format!("firmware.{at}"), &need.name).value(&firmware::short_status(need, all)).pane(CardPane { lines, ..CardPane::default() })
            })
            .collect();
        if let Some(e) = unread {
            let lines = vec![("EmuSen's runtime could not say which firmware this console needs.".to_owned(), e)];
            rows.insert(0, CardRow::new("firmware.unread", "Firmware not read").pane(CardPane { lines, ..CardPane::default() }));
        }
        if let Some(folder) = folder {
            if self.eclipse.enabled {
                if let Some(last) = rows.last_mut() {
                    last.section_end = true;
                }
            }
            rows.push(CardRow::new(&format!("{OPEN_FOLDER}{folder}"), "Open Folder"));
        }
        rows
    }

    /// The build kept for Roll Back, by its date, where the tool keeps one.
    pub(super) fn kept_build(&self, row: &Core) -> Option<String> {
        let previous = self.info_of(row)?.get("previous")?;
        text(previous, "build").filter(|b| !b.is_empty())
    }
}
