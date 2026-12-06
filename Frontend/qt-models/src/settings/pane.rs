use super::*;

impl SettingsView {
    /// The stored texts of a key's row: one, or one per console it is set for, a blank or a console without one at the default.
    pub(crate) fn stored(&self, keyed: &Keyed<'_>) -> Vec<String> {
        let key = text_of(&keyed.row["key"]);
        let default = text_of(&keyed.row["default"]);
        if keyed.consoles.is_empty() {
            let val = at(self.document(keyed.model), &key).map(text_of).filter(|t| !t.is_empty()).unwrap_or(default);
            let normalized = if key == "Appearance" && val == "light" { "dawn".to_owned() } else { val };
            return vec![normalized];
        }
        let held = |c: &String| at(&self.read.graphics, &format!("Consoles.{c}.{key}")).map(text_of).filter(|t| !t.is_empty());
        keyed.consoles.iter().map(|c| held(c).unwrap_or_else(|| default.clone())).collect()
    }

    /// A key's values and their words: a switch's two, a choice's, the machine's devices where the row asks for them, and a stored value none of them is, kept as itself.
    pub(super) fn choices(&self, entry: &Value, keyed: &Keyed<'_>) -> Vec<(String, String)> {
        let mut choices: Vec<(String, String)> = match keyed.row["kind"].as_str() {
            Some("switch") => vec![("false".into(), self.word("off")), ("true".into(), self.word("on"))],
            _ => strings(&keyed.row["choices"]).into_iter().zip(strings(&keyed.row["choice_labels"])).collect(),
        };
        if entry["more"] == "outputs" {
            for device in &self.read.outputs {
                if !choices.iter().any(|(v, _)| v == device) {
                    choices.push((device.clone(), device.clone()));
                }
            }
        }
        for stored in self.stored(keyed) {
            if keyed.row["kind"] != "count" && !choices.iter().any(|(v, _)| same(&stored, v)) {
                choices.push((stored.clone(), stored));
            }
        }
        choices
    }

    /// Sound's Output entry from the description, shared by the Output row and the Output choices page.
    pub(super) fn output_entry(&self) -> Option<Value> {
        self.description["sections"]
            .as_array()?
            .iter()
            .find(|s| s["id"] == "sound")?["rows"]
            .as_array()?
            .iter()
            .find(|r| r["id"] == "output")
            .cloned()
    }

    /// Sound's Output choices (System default, machine devices, and any unplugged stored device).
    pub(super) fn output_choices(&self) -> Vec<(String, String)> {
        let Some(entry) = self.output_entry() else { return Vec::new() };
        let Some(keyed) = self.keyed(&entry) else { return Vec::new() };
        self.choices(&entry, &keyed)
    }

    /// The currently stored SoundOutputDevice value, defaulting to Galaxia's default when blank.
    pub(super) fn output_stored(&self) -> String {
        let Some(entry) = self.output_entry() else { return String::new() };
        let Some(keyed) = self.keyed(&entry) else { return String::new() };
        self.stored(&keyed).into_iter().next().unwrap_or_default()
    }

    /// The Output row's sentence for a given device label, read from Sound's description entry.
    pub(crate) fn output_sentence(&self, label: &str) -> String {
        let Some(entry) = self.output_entry() else { return String::new() };
        let by = &entry["pane"]["by_value"];
        let line = by.get(label).or_else(|| by.get("*")).map(text_of).unwrap_or_default();
        self.fill(&line, label)
    }

    /// The CRT row's choices: off, then each of the filter's setting's named values.
    pub(crate) fn filter_choices(&self, entry: &Value) -> Vec<String> {
        let filter = self.filter(entry);
        let setting = filter.and_then(|f| f["settings"].as_array()?.iter().find(|s| s["id"] == entry["setting"]));
        let mut out = vec![self.word("off")];
        out.extend(setting.map(|s| strings(&s["choices"])).unwrap_or_default());
        out
    }

    pub(super) fn filter(&self, entry: &Value) -> Option<&Value> {
        self.filter_keyed(&entry["filter"])
    }

    pub(crate) fn filter_keyed(&self, key: &Value) -> Option<&Value> {
        self.read.catalogue["filters"].as_array()?.iter().find(|f| f["key"] == *key)
    }

    /// The word a console's `ScreenFilter` holds for a filter of the catalogue: the filter's name there.
    pub(crate) fn filter_name(&self, key: &Value) -> String {
        self.filter_keyed(key).map_or_else(|| text_of(key), |f| text_of(&f["name"]))
    }

    /// Each console's choice on the CRT row: 0 off, else 1 and the setting's value there or its initial value.
    pub(super) fn filter_at(&self, entry: &Value) -> Vec<usize> {
        self.consoles(entry["consoles"].as_str().unwrap_or("every")).iter().map(|c| self.filter_tier(entry, c)).collect()
    }

    /// A console's choice on the CRT row: 0 off, else 1 and the setting's value there or its initial value.
    pub(crate) fn filter_tier(&self, entry: &Value, c: &str) -> usize {
        let name = self.filter_name(&entry["filter"]);
        let setting = text_of(&entry["setting"]);
        let initial = self
            .filter(entry)
            .and_then(|f| f["settings"].as_array()?.iter().find(|s| s["id"] == entry["setting"]))
            .and_then(|s| s["initial"].as_u64())
            .map_or(0.0, |b| f64::from(f32::from_bits(b as u32)));
        let chosen = at(&self.read.graphics, &format!("Consoles.{c}.ScreenFilter")).map(text_of).unwrap_or_default();
        if chosen != name {
            return 0;
        }
        let held = self.read.graphics.get("ShaderParameters").and_then(|p| p.get(c)).and_then(|p| p.get(&name)).and_then(|p| p.get(&setting));
        1 + held.map(text_of).and_then(|t| t.parse::<f64>().ok()).unwrap_or(initial).max(0.0) as usize
    }

    /// One index for a row set across consoles, where they agree.
    pub(super) fn agreed(at: &[usize]) -> Option<usize> {
        let first = *at.first()?;
        at.iter().all(|i| *i == first).then_some(first)
    }

    /// A row's value words and, for a row of values, the chosen index among its choices.
    pub(super) fn value(&self, entry: &Value) -> (String, Option<usize>, usize) {
        if let Some(keyed) = self.keyed(entry) {
            if keyed.row["kind"] == "count" {
                return (self.stored(&keyed).first().cloned().unwrap_or_default(), None, 0);
            }
            let choices = self.choices(entry, &keyed);
            let held: Vec<usize> = self.stored(&keyed).iter().filter_map(|s| choices.iter().position(|(v, _)| same(s, v))).collect();
            return match Self::agreed(&held) {
                Some(i) => (choices[i].1.clone(), Some(i), choices.len()),
                None if keyed.consoles.is_empty() => (String::new(), None, choices.len()),
                None => (self.word("every"), None, choices.len()),
            };
        }
        if entry.get("filter").is_some() {
            let choices = self.filter_choices(entry);
            return match Self::agreed(&self.filter_at(entry)) {
                Some(i) => (choices.get(i).cloned().unwrap_or_default(), Some(i), choices.len()),
                None => (self.word("every"), None, choices.len()),
            };
        }
        let spec = &entry["value"];
        if let Some(fact) = spec["fact"].as_str() {
            return (self.fact(fact), None, 0);
        }
        let Some(text) = self.read_from(spec) else { return (String::new(), None, 0) };
        let words = spec["words"].get(&text).and_then(Value::as_str);
        let shown = match (words, text.is_empty()) {
            (Some(w), _) => w.to_owned(),
            (None, true) => text_of(&spec["blank"]),
            (None, false) => text,
        };
        (shown, None, 0)
    }

    /// The text a value spec's `from` names, `Model Key`, as its document holds it.
    pub(super) fn read_from(&self, spec: &Value) -> Option<String> {
        let from = spec["from"].as_str()?;
        let (model, key) = from.split_once(' ').unwrap_or((from, ""));
        Some(at(self.document(model), key).map(text_of).unwrap_or_default())
    }

    /// Whether a row's value is a code: its spec says so, and it shows a fact or the text read, not the blank's words.
    pub(super) fn is_code(&self, entry: &Value) -> bool {
        let spec = &entry["value"];
        spec["code"] == true && (spec.get("fact").is_some() || self.read_from(spec).is_some_and(|text| !text.is_empty()))
    }

    pub(super) fn fact(&self, name: &str) -> String {
        match name {
            "version" => words::version_line(),
            "bare_version" => env!("EMUSEN_VERSION").to_owned(),
            "running" => match self.facts["running"].as_str() {
                Some(t) if !t.is_empty() => t.to_owned(),
                _ => self.word("last_game"),
            },
            "games" => words::counted(self.facts["games"].as_u64().unwrap_or(0) as usize, &self.word("game"), &self.word("games")),
            _ => String::new(),
        }
    }


    /// The pane of a row shown, by its index.
    pub fn pane(&self, index: usize) -> Pane {
        self.pane_of(self.entries().get(index).cloned())
    }

    /// The pane of a row by its entry, for a caller that holds the page's entries already.
    pub(crate) fn pane_of(&self, entry: Option<Value>) -> Pane {
        if let Some(pane) = self.controller_pane(entry.as_ref()) {
            return pane;
        }
        if let Some(mut pane) = entry.as_ref().and_then(|e| self.shaders_pane(e)) {
            if pane.preview == Preview::Picture && pane.shot.is_empty() {
                pane.shot = self.read.shot.clone().unwrap_or_default();
            }
            return pane;
        }
        if let Some(pane) = entry.as_ref().and_then(|e| self.themes_pane(e)) {
            return pane;
        }
        if let Some(pane) = entry.as_ref().and_then(|e| self.scrape_pane(e)) {
            return pane;
        }
        let Some(entry) = entry else { return Pane::default() };
        if let Some(words) = self.console_pane(&entry) {
            let mut lines = words.lines.into_iter();
            return Pane { sentence: lines.next().unwrap_or_default(), lines: lines.collect(), muted: words.muted, tones: words.tones, ..Pane::default() };
        }
        if entry["output"].is_string() {
            let label = text_of(&entry["output_label"]);
            let muted = self.output_entry().map(|e| strings(&e["pane"]["muted"])).unwrap_or_default();
            return Pane { sentence: self.output_sentence(&label), muted, ..Pane::default() };
        }
        if entry["about_row"] == true {
            let systems = self.read.consoles.consoles.iter().filter(|c| c.runs()).count();
            let cores = self.read.consoles.cores.len();
            let summary = if systems > 0 {
                format!("{systems} active systems · {cores} registered cores · Two Faces architecture")
            } else {
                "Rust native cores & Platform ABI paired with Qt 6 Wayland Big Picture.".to_owned()
            };
            return Pane {
                preview: Preview::Mark,
                sentence: text_of(&entry["about"]),
                lines: vec![env!("EMUSEN_VERSION").to_owned()],
                muted: vec![summary],
                ..Pane::default()
            };
        }
        let keyed = self.keyed(&entry);
        let (value, chosen, count) = self.value(&entry);
        let pane = &entry["pane"];
        let choices = keyed.as_ref().map(|k| choice_heads(&self.choices(&entry, k))).unwrap_or_default();
        let fill = |line: &str| self.fill(&line.replace("{choices}", &choices), &value);
        let hint = keyed.as_ref().map_or_else(|| text_of(&entry["hint"]), |k| text_of(&k.row["hint"]));
        let by_value = pane["by_value"].get(&value).or_else(|| pane["by_value"].get("*"));
        let sentence = by_value.or(pane.get("sentence")).map_or(hint, text_of);
        let preview = match pane["preview"].as_str() {
            Some("picture") => Preview::Picture,
            Some("meter") => Preview::Meter,
            Some("variants") => Preview::Variants,
            Some("sizes") => Preview::Sizes,
            Some("buttons") => Preview::Buttons,
            Some("folder") => Preview::Folder,
            Some("mark") => Preview::Mark,
            _ if self.chip_start().is_some() => Preview::Chips,
            _ => Preview::None,
        };
        let meter = match (chosen, count) {
            (Some(i), n) if n > 1 => i as f64 / (n - 1) as f64,
            _ => 0.0,
        };
        let samples = match (&keyed, preview) {
            // Each size's scale is the kit's, which applies the text size to every screen.
            (Some(k), Preview::Sizes) => self.choices(&entry, k).into_iter().map(|(v, w)| (format!("{w} · {}", self.word("sample")), text_scale_of(&v))).collect(),
            (Some(k), Preview::Variants) => self.choices(&entry, k).into_iter().take(3).map(|(_, w)| (w, 1.0)).collect(),
            (_, Preview::Folder) => {
                let games = self.facts["games"].as_u64().unwrap_or(0) as usize;
                let under = self.word(if games == 1 { "game_under" } else { "games_under" });
                vec![(words::grouped(games), 1.0), (under, 1.0), (value.clone(), 1.0)]
            }
            _ => Vec::new(),
        };
        let (caption, muted) = if let Some(start) = self.chip_start() {
            let group = match self.page() {
                Some(Page::Group(g)) => g.as_str(),
                _ => "",
            };
            let entries = self.entries();
            let chips = &entries[start..];
            let on = chips.iter().filter(|e| self.keyed(e).is_some_and(|k| self.stored(&k).iter().all(|s| schema::is_on(s)))).count();
            let heading = text_of(&self.description["groups"][group]["_heading"]);
            let summary = text_of(&self.description["groups"][group]["_summary"]).replace("{on}", &on.to_string()).replace("{total}", &chips.len().to_string());
            (heading, vec![summary])
        } else {
            (pane["caption"].as_str().map(fill).unwrap_or_default(), strings(&pane["muted"]).iter().map(|l| fill(l)).collect())
        };
        Pane {
            sentence: fill(&sentence),
            lines: strings(&pane["lines"]).iter().map(|l| fill(l)).collect(),
            muted,
            preview,
            caption,
            meter,
            samples,
            tones: Vec::new(),
            shot: if preview == Preview::Picture { self.read.shot.clone().unwrap_or_default() } else { String::new() },
        }
    }

    /// A line's names filled: `{value}` the row's words, a fact by its name, and `{Model Key}` a key's words.
    pub(crate) fn fill(&self, line: &str, value: &str) -> String {
        let mut out = String::new();
        let mut rest = line;
        while let Some(open) = rest.find('{') {
            out.push_str(&rest[..open]);
            let Some(close) = rest[open..].find('}') else { break };
            let name = &rest[open + 1..open + close];
            let said = match name {
                "value" => value.to_owned(),
                "console" => self.console().map(|c| c.name.clone()).unwrap_or_default(),
                n if n.contains(' ') => self.value(&json!({ "row": n, "value": { "from": n } })).0,
                n => self.fact(n),
            };
            out.push_str(&said);
            rest = &rest[open + close + 1..];
        }
        out.push_str(rest);
        out
    }


    /// Telemetry rows shown on EmuSen -> About.
    pub(crate) fn about_entries() -> Vec<Value> {
        vec![
            json!({ "id": "about:release", "about_row": true, "label": "EmuSen Release", "value_text": env!("EMUSEN_VERSION"), "code": true, "about": "Installed build version." }),
            json!({ "id": "about:core_abi", "about_row": true, "label": "Native Core ABI (emusen_core.h)", "value_text": "v1.19", "code": true, "about": "Versioned native core boundary shared by Cycle and Byte faces." }),
            json!({ "id": "about:platform_abi", "about_row": true, "label": "Platform C ABI (emusen_platform.h)", "value_text": "v50", "code": true, "about": "Platform services boundary for settings, library, pads, and shaders." }),
            json!({ "id": "about:crystal_api", "about_row": true, "label": "Crystal Frontend API (emusen_crystal.h)", "value_text": "v2.1", "code": true, "about": "Runtime orchestration boundary for sessions, saves, and tools." }),
            json!({ "id": "about:theme_api", "about_row": true, "label": "Theme Schema API", "value_text": "v1.29", "code": true, "about": "Read-only EmuSen.Theme singleton surface exposed to QML themes." }),
            json!({ "id": "about:stack", "about_row": true, "label": "Frontend & Compositor Stack", "value_text": "Rust + Qt 6 · Wayland · Vulkan", "code": true, "about": "Native Wayland rendering and Vulkan shader presentation stack." }),
            json!({ "id": "about:rom_safety", "about_row": true, "label": "ROM Safety Policy", "value_text": "ROM Folder Read-Only", "code": false, "about": "EmuSen never moves, renames, or deletes files in your ROM directory." }),
            json!({ "id": "about:licences", "about_row": true, "label": "Open Source Licences & Attribution", "value_text": "Viewer [Planned]", "code": false, "about": "Serenity CRT, ES-DE Theme Catalog, Libretro & CheatDevicePS2 credits." }),
        ]
    }

    /// Human-readable active sound output device label.
    pub(crate) fn output_stored_label(&self) -> String {
        let stored = self.output_stored();
        self.output_choices()
            .into_iter()
            .find(|(v, _)| *v == stored)
            .map(|(_, label)| label)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "System default".to_owned())
    }

    /// Audio pipeline telemetry lines for Sound and Sound -> Output.
    pub(crate) fn sound_pipeline_lines(&self) -> Vec<String> {
        let sync = self.applies_as("sync_to_display");
        let resampler = if sync { "DynamicRateControl ±0.5%" } else { "Fixed Rate" };
        let mut lines = vec![
            format!("Active Sink: {}", self.output_stored_label()),
            "Menu Cues: 48 kHz Dedicated Stream".to_owned(),
            format!("Display Resampler: {resampler}"),
            "Hot-Unplug Policy: Fallback to System default".to_owned(),
        ];
        if !self.sound_test_cue_notice.is_empty() {
            lines.push(self.sound_test_cue_notice.clone());
        }
        lines
    }

}
