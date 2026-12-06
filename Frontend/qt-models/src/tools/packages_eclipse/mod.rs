// Eclipse Packages workspace (#22 Library, #23 Layers, #69 Package Page) over library-tool and Galaxia manifests.

mod navigation;
mod patches;
mod projection;
mod scan;
#[cfg(test)]
mod tests;

#[allow(unused_imports)]
pub(crate) use projection::format_bytes;

use super::{Action, Effect};
use crate::clients::ClientSource;
use crate::library::LibrarySource;
use crate::question::Question;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const SCREEN_LIBRARY: i32 = 5;
pub const SCREEN_LAYERS: i32 = 6;
pub const SCREEN_PAGE: i32 = 7;

pub const CHOOSE_PATCH_FILE: &str = "packages:choosePatchFile";
const ASK_BATCH: &str = "pkg:batch";
const ASK_SINGLE: &str = "pkg:single";
const ASK_REMOVE_PATCH: &str = "pkg:rm-patch";
const ASK_INFO: &str = "pkg:info";

const DISC_EXTENSIONS: [&str; 6] = ["cue", "chd", "iso", "cso", "m3u", "gdi"];
const PATCH_FILTER_LABEL: &str = "Patches (*.ips *.bps *.ups)";
const ALL_FILES_FILTER_LABEL: &str = "All files (*)";

const FILTERS: [(&str, &str); 8] = [
    ("all", "All Entries"),
    ("packaged", "Folder Package"),
    ("unpackaged", "Loose ROMs"),
    ("patched", "Has Soft-Patches"),
    ("linked", "Linked Mode"),
    ("self", "Self-Contained"),
    ("zip", ".zip Archive"),
    ("needs_check", "Needs Verify"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum JobKind {
    Convert,
    MakeLinked,
    MakeSelfContained,
    Check,
    Zip,
    Migrate,
}

impl JobKind {
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "convert" => Some(Self::Convert),
            "make-linked" => Some(Self::MakeLinked),
            "make-self" => Some(Self::MakeSelfContained),
            "check" => Some(Self::Check),
            "zip" => Some(Self::Zip),
            "migrate" => Some(Self::Migrate),
            _ => None,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Convert => "convert",
            Self::MakeLinked => "make-linked",
            Self::MakeSelfContained => "make-self",
            Self::Check => "check",
            Self::Zip => "zip",
            Self::Migrate => "migrate",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Convert => "Convert to CHD",
            Self::MakeLinked => "Make linked",
            Self::MakeSelfContained => "Make self-contained",
            Self::Check => "Verify package",
            Self::Zip => "Write portable .zip",
            Self::Migrate => "Copy stores in",
        }
    }

    pub fn short_tag(self) -> &'static str {
        match self {
            Self::Convert => "Convert",
            Self::MakeLinked => "Package",
            Self::MakeSelfContained => "Self-contained",
            Self::Check => "Check",
            Self::Zip => "Zip",
            Self::Migrate => "Stores",
        }
    }

    pub fn changes_library(self) -> bool {
        matches!(self, Self::Convert | Self::MakeLinked | Self::MakeSelfContained | Self::Check)
    }

    pub fn request(self, target: &str) -> Value {
        match self {
            Self::Convert => json!({ "op": "convert", "paths": [target] }),
            Self::MakeLinked => json!({ "op": "pkg-make", "paths": [target], "self_contained": false, "zip": false }),
            Self::MakeSelfContained => json!({ "op": "pkg-make", "paths": [target], "self_contained": true, "zip": false }),
            Self::Check => json!({ "op": "pkg-check", "paths": [target] }),
            Self::Zip => json!({ "op": "pkg-zip", "paths": [target] }),
            Self::Migrate => json!({ "op": "pkg-migrate", "paths": [target] }),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PatchLayer {
    pub index: usize,
    pub file: String,
    pub name: String,
    pub format: String,
    pub sha1: String,
    pub source_crc32: Option<String>,
    pub target_crc32: Option<String>,
    pub source_sha1: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PackageEntry {
    pub key: String,
    pub packaged: bool,
    pub pkg_rel: String,
    pub pkg_full_dir: String,
    pub game_rel: String,
    pub game_full_path: String,
    pub title: String,
    pub system: String,
    pub console: String,
    pub core_name: String,
    pub mode: String,
    pub state: String,
    pub state_words: String,
    pub last_run: String,
    pub folder_bytes: u64,
    pub game_bytes: u64,
    pub original_bytes: u64,
    pub chd_bytes: u64,
    pub convertible: bool,
    pub is_chd: bool,
    pub is_disc: bool,
    pub has_zip: bool,
    pub retroarch_compat: bool,
    pub identity: String,
    pub dump_ext: String,
    pub dump_sha1: String,
    pub dump_crc32: String,
    pub patched_size: u64,
    pub patched_crc32: String,
    pub patches: Vec<PatchLayer>,
}

impl PackageEntry {
    pub fn display_bytes(&self) -> u64 {
        if self.packaged { self.folder_bytes.max(self.game_bytes) } else { self.game_bytes }
    }

    pub fn needs_check(&self) -> bool {
        self.packaged && !matches!(self.state.as_str(), "ok" | "verified")
    }

    pub fn can_run(&self, kind: JobKind) -> bool {
        match kind {
            JobKind::Convert => self.convertible,
            JobKind::MakeLinked => !self.packaged,
            JobKind::MakeSelfContained => self.mode != "self-contained",
            JobKind::Check | JobKind::Migrate => self.packaged,
            JobKind::Zip => self.packaged && self.mode == "self-contained",
        }
    }

    pub fn smart_default_job(&self) -> Option<JobKind> {
        if self.convertible {
            Some(JobKind::Convert)
        } else if !self.packaged {
            Some(JobKind::MakeLinked)
        } else if self.needs_check() {
            Some(JobKind::Check)
        } else {
            Some(JobKind::Check)
        }
    }

    pub fn job_target(&self, kind: JobKind) -> String {
        match kind {
            JobKind::Convert => {
                if !self.game_rel.is_empty() { self.game_rel.clone() } else { self.pkg_rel.clone() }
            }
            JobKind::MakeLinked | JobKind::MakeSelfContained if !self.packaged => self.game_rel.clone(),
            _ => {
                if !self.pkg_rel.is_empty() { self.pkg_rel.clone() } else { self.game_rel.clone() }
            }
        }
    }

    pub fn open_folder_target(&self) -> Option<String> {
        if self.packaged && !self.pkg_full_dir.is_empty() {
            return Some(self.pkg_full_dir.clone());
        }
        if !self.game_full_path.is_empty() {
            return Path::new(&self.game_full_path).parent().map(|p| p.to_string_lossy().into_owned());
        }
        None
    }

    fn format_label(&self) -> String {
        if self.convertible {
            return "CUE/BIN disc".to_owned();
        }
        if self.is_chd {
            return "CHD disc".to_owned();
        }
        let ext = if self.dump_ext.is_empty() { "ROM" } else { self.dump_ext.as_str() };
        if self.is_disc { format!("{ext} disc") } else { format!("{ext} cartridge") }
    }

    fn status_label(&self) -> String {
        match self.state.as_str() {
            "ok" | "verified" => "Healthy".to_owned(),
            "changed" => "Changed dump".to_owned(),
            "missing" => "Missing".to_owned(),
            "moved" => "Moved".to_owned(),
            "refused" => "Refused".to_owned(),
            _ if !self.packaged => "Not packaged".to_owned(),
            other => title_case_word(other),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct PendingExec {
    pub op_name: String,
    pub entry_key: String,
    pub request: Value,
    pub changes_library: bool,
    pub is_scan: bool,
    pub batch_key: Option<String>,
}

#[derive(Clone, Debug)]
enum ReorderPhase {
    Removing { remaining_index: usize },
    Adding { next_pos: usize },
    RollingClean { remaining_index: usize },
    RollingRestore { next_pos: usize },
}

#[derive(Clone, Debug)]
struct ReorderRun {
    entry_key: String,
    pkg_rel: String,
    low: usize,
    staged_dir: PathBuf,
    desired_paths: Vec<PathBuf>,
    original_paths: Vec<PathBuf>,
    phase: ReorderPhase,
    error_words: Option<String>,
}

#[derive(Clone, Debug)]
struct PendingSingle {
    entry_key: String,
    kind: JobKind,
    target: String,
}

#[derive(Clone, Debug)]
struct PendingRemovePatch {
    entry_key: String,
    pkg_rel: String,
    one_based_index: usize,
    patch_title: String,
}

#[derive(Default)]
pub(crate) struct EclipsePackages {
    pub enabled: bool,
    pub client: Option<Arc<ClientSource>>,
    pub library_root: Option<String>,
    pub packages_root: Option<String>,
    pub compressed_root: Option<String>,
    pub system_names: HashMap<String, String>,
    pub core_names: HashMap<String, String>,
    pub entries: Vec<PackageEntry>,
    pub scan_active: bool,
    pub scan_buffer: Vec<PackageEntry>,
    pub scan_seen_keys: BTreeSet<String>,
    pub disk_free_bytes: u64,
    pub screen: i32,
    pub layers_return_screen: i32,
    pub active_filter: String,
    pub console_scope: String,
    pub search: String,
    pub focus_zone: usize,
    pub focused_filter_idx: usize,
    pub focused_key: Option<String>,
    pub focused_tile_idx: usize,
    pub page_key: Option<String>,
    pub focused_page_action_idx: usize,
    pub layers_key: Option<String>,
    pub layers_zone: usize,
    pub focused_stack_idx: usize,
    pub focused_layers_action_idx: usize,
    pub batch_queue: BTreeMap<String, JobKind>,
    pub pending_execs: Vec<PendingExec>,
    pub active_exec: Option<PendingExec>,
    pending_single: Option<PendingSingle>,
    pending_remove_patch: Option<PendingRemovePatch>,
    pending_patch_target: Option<(String, String)>,
    reorder: Option<ReorderRun>,
    last_error: Option<String>,
    pub notice_text: String,
    pub library_changed: bool,
    pub dialog_folder: String,
}

impl EclipsePackages {
    pub fn set_notice(&mut self, msg: &str) {
        self.notice_text = msg.to_owned();
    }
    pub fn new() -> Self {
        Self {
            screen: SCREEN_LIBRARY,
            layers_return_screen: SCREEN_LIBRARY,
            active_filter: "all".to_owned(),
            console_scope: "All consoles".to_owned(),
            focus_zone: 1,
            layers_zone: 1,
            ..Self::default()
        }
    }

    pub fn screen_code(&self) -> i32 {
        if self.screen == 0 { SCREEN_LIBRARY } else { self.screen }
    }

    pub fn attach(&mut self, platform_library: &str, cores: &str) {
        if self.client.is_some() || platform_library.is_empty() {
            return;
        }
        if let Ok(client) = crate::clients::source_for(platform_library, cores) {
            if let Ok(scan) = client.scan_request() {
                self.library_root = scan.roots.first().cloned();
                self.packages_root = scan.packages;
                self.compressed_root = scan.compressed;
            }
            if self.library_root.is_none() {
                self.library_root = client
                    .settings()
                    .ok()
                    .and_then(|s| s.get("RomDirectory").and_then(Value::as_str).map(str::to_owned));
            }
            self.load_system_metadata(&client);
            self.client = Some(Arc::new(client));
            self.refresh_disk_free();
        }
    }

    fn load_system_metadata(&mut self, client: &ClientSource) {
        let Ok(systems) = client.systems() else { return };
        let engines: HashMap<String, crate::library::Engine> = client.engines(&systems).unwrap_or_default().into_iter().collect();
        for sys in systems {
            self.system_names.insert(sys.id.to_lowercase(), sys.console.clone());
            self.system_names.insert(sys.esde_system.to_lowercase(), sys.console.clone());
            self.system_names.insert(sys.console.to_lowercase(), sys.console.clone());
            if let Some(eng) = engines.get(&sys.id) {
                let shown = if eng.name.is_empty() { &eng.id } else { &eng.name };
                self.core_names.insert(sys.console.to_lowercase(), shown.clone());
                self.core_names.insert(sys.id.to_lowercase(), shown.clone());
                self.core_names.insert(sys.esde_system.to_lowercase(), shown.clone());
            }
        }
    }

    pub fn refresh_disk_free(&mut self) {
        let probe = self
            .packages_root
            .as_deref()
            .or(self.library_root.as_deref())
            .map(Path::new);
        if let Some(p) = probe {
            self.disk_free_bytes = disk_free_bytes(p);
        }
    }

    pub fn action(&self) -> Option<Action> {
        Some(Action::new("open-page", "Open"))
    }

    pub fn dialog_name_filters(&self) -> Vec<String> {
        vec![PATCH_FILTER_LABEL.to_owned(), ALL_FILES_FILTER_LABEL.to_owned()]
    }
}

fn notice_question(title: &str, sentences: &[&str]) -> Question {
    Question {
        title: title.to_owned(),
        sentences: sentences.iter().map(|s| (*s).to_owned()).collect(),
        caption: String::new(),
        choices: vec!["OK".to_owned()],
        back: Some(0),
        picture: String::new(),
    }
}

fn title_case_word(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => format!("{}{}", c.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

#[cfg(unix)]
fn disk_free_bytes(path: &Path) -> u64 {
    let mut probe = path;
    while !probe.exists() {
        let Some(parent) = probe.parent() else { return 0 };
        probe = parent;
    }
    let Ok(cstr) = std::ffi::CString::new(probe.as_os_str().to_string_lossy().as_bytes()) else {
        return 0;
    };
    let mut vfs: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(cstr.as_ptr(), &mut vfs) } == 0 {
        (vfs.f_bavail as u64).saturating_mul(vfs.f_frsize as u64)
    } else {
        0
    }
}

#[cfg(not(unix))]
fn disk_free_bytes(_path: &Path) -> u64 {
    0
}
