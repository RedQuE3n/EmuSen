//! Public telemetry snapshot types and internal sampler/cache state definitions.

use crate::tree::{self, Directory, Tree};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::time::Instant;

/// Caller-supplied path overrides and options deserialized from `paths_json`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct TelemetryPaths {
    pub data_store: Option<String>,
    pub games: Option<String>,
    pub saves: Option<String>,
    pub save_states: Option<String>,
    pub packages: Option<String>,
    pub media: Option<String>,
    pub artwork: Option<String>,
    pub screenshots: Option<String>,
    pub shaders: Option<String>,
    pub themes: Option<String>,
    pub cores: Option<String>,
    pub firmware: Option<String>,
    pub logs: Option<String>,
    pub unpacked: Option<String>,
    pub compressed: Option<String>,
    pub gpu_pci_slot: Option<String>,
    pub gpu_vendor: Option<String>,
    pub gpu_device: Option<String>,
    pub refresh_storage: bool,
    pub async_storage: bool,
}

impl TelemetryPaths {
    /// Builds path configuration from a Galaxia `Tree` (writable directories only; games left unset).
    pub fn from_tree(tree: &Tree) -> Self {
        let dir = |d| tree.directory(d).map(|p| p.to_string_lossy().into_owned());
        Self {
            data_store: Some(tree.home().to_string_lossy().into_owned()),
            saves: dir(Directory::Saves),
            save_states: dir(Directory::SaveStates),
            packages: dir(Directory::Packages),
            media: dir(Directory::Media),
            artwork: dir(Directory::Artwork),
            screenshots: dir(Directory::Screenshots),
            shaders: dir(Directory::Shaders),
            themes: dir(Directory::Themes),
            cores: dir(Directory::Cores),
            firmware: dir(Directory::Firmware),
            logs: dir(Directory::Logs),
            unpacked: dir(Directory::Unpacked),
            compressed: dir(Directory::Compressed),
            ..Self::default()
        }
    }

    fn has_any_explicit_category(&self) -> bool {
        [
            &self.saves,
            &self.save_states,
            &self.packages,
            &self.media,
            &self.artwork,
            &self.screenshots,
            &self.shaders,
            &self.themes,
            &self.cores,
            &self.firmware,
            &self.logs,
            &self.unpacked,
            &self.compressed,
            &self.games,
        ]
        .into_iter()
        .any(Option::is_some)
    }
}

/// Complete host and EmuSen process telemetry snapshot serialized as JSON.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SysTelemetrySnapshot {
    pub schema: u32,
    pub host: HostTelemetry,
    pub process: ProcessTelemetry,
}

/// Host CPU, memory, GPU, and storage mount metrics.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HostTelemetry {
    pub cpu: HostCpu,
    pub memory: Option<HostMemory>,
    pub gpu: Option<HostGpu>,
    pub gpus: Vec<HostGpu>,
    pub mounts: Vec<HostMount>,
}

/// Host CPU topology, frequencies, and utilization.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HostCpu {
    pub model: Option<String>,
    pub physical_cores: u32,
    pub logical_cores: u32,
    pub avg_mhz: Option<f64>,
    pub max_mhz: Option<f64>,
    pub total_pct: Option<f64>,
    pub iowait_pct: Option<f64>,
    pub per_core: Vec<CpuCoreInfo>,
}

/// Frequency and utilization for a single logical CPU core.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CpuCoreInfo {
    pub id: u32,
    pub mhz: Option<f64>,
    pub max_mhz: Option<f64>,
    pub busy_pct: Option<f64>,
    pub iowait_pct: Option<f64>,
}

/// Host physical memory and swap usage in bytes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostMemory {
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_bytes: u64,
    pub free_bytes: u64,
    pub buffers_bytes: u64,
    pub cached_bytes: u64,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
    pub swap_free_bytes: u64,
}

/// Host GPU telemetry read from DRM sysfs; unavailable attributes remain `None`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HostGpu {
    pub card: String,
    pub driver: Option<String>,
    pub vendor: Option<String>,
    pub device: Option<String>,
    pub pci_slot: Option<String>,
    pub name: Option<String>,
    pub boot_vga: bool,
    pub busy_pct: Option<f64>,
    pub mem_busy_pct: Option<f64>,
    pub vram_used_bytes: Option<u64>,
    pub vram_total_bytes: Option<u64>,
    pub gtt_used_bytes: Option<u64>,
    pub temp_c: Option<f64>,
    pub sclk_mhz: Option<f64>,
}

/// Deduplicated host filesystem mount entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostMount {
    pub mountpoint: String,
    pub fs_type: String,
    pub roles: Vec<String>,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub free_bytes: u64,
}

/// Process-level CPU, thread groups, memory, DRM GPU, and Galaxia storage footprint.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProcessTelemetry {
    pub pid: u32,
    pub cpu_total_host_pct: Option<f64>,
    pub cpu_one_core_pct: Option<f64>,
    pub peak_thread_one_core_pct: Option<f64>,
    pub single_core_bound: bool,
    pub threads: Vec<ThreadInfo>,
    pub thread_groups: BTreeMap<String, ThreadGroupUsage>,
    pub memory: Option<ProcessMemory>,
    pub gpu: ProcessGpuUsage,
    pub storage: StorageFootprint,
}

/// Single thread CPU usage and assigned functional group.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThreadInfo {
    pub tid: u32,
    pub comm: String,
    pub group: String,
    pub cpu_one_core_pct: Option<f64>,
    pub cpu_total_host_pct: Option<f64>,
}

/// Aggregate thread count and CPU usage for one thread group.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ThreadGroupUsage {
    pub count: u32,
    pub cpu_one_core_pct: Option<f64>,
    pub cpu_total_host_pct: Option<f64>,
}

/// Process memory footprint from `/proc/self/smaps_rollup` or `/proc/self/status`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessMemory {
    pub rss_bytes: u64,
    pub pss_bytes: Option<u64>,
    pub private_bytes: Option<u64>,
    pub swap_bytes: Option<u64>,
}

/// Per-process DRM GPU engine percentages and VRAM/GTT allocations from fdinfo.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ProcessGpuUsage {
    pub available: bool,
    pub gfx_pct: Option<f64>,
    pub compute_pct: Option<f64>,
    pub copy_pct: Option<f64>,
    pub vram_bytes: Option<u64>,
    pub gtt_bytes: Option<u64>,
    pub clients: u32,
}

/// Cached directory size breakdown separating writable Galaxia data from read-only games.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageFootprint {
    pub pending: bool,
    pub stale: bool,
    pub categories: StorageCategories,
    pub writable_total_bytes: u64,
    pub games_library_bytes: Option<u64>,
}

/// Byte counts per writable Galaxia directory category.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageCategories {
    pub saves: u64,
    pub save_states: u64,
    pub packages: u64,
    pub media: u64,
    pub artwork: u64,
    pub screenshots: u64,
    pub shaders: u64,
    pub themes: u64,
    pub cores: u64,
    pub firmware: u64,
    pub logs: u64,
    pub unpacked: u64,
    pub compressed: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct ResolvedStoragePaths {
    pub(super) data_store: Option<PathBuf>,
    pub(super) games: Option<PathBuf>,
    pub(super) saves: Option<PathBuf>,
    pub(super) save_states: Option<PathBuf>,
    pub(super) packages: Option<PathBuf>,
    pub(super) media: Option<PathBuf>,
    pub(super) artwork: Option<PathBuf>,
    pub(super) screenshots: Option<PathBuf>,
    pub(super) shaders: Option<PathBuf>,
    pub(super) themes: Option<PathBuf>,
    pub(super) cores: Option<PathBuf>,
    pub(super) firmware: Option<PathBuf>,
    pub(super) logs: Option<PathBuf>,
    pub(super) unpacked: Option<PathBuf>,
    pub(super) compressed: Option<PathBuf>,
}

impl ResolvedStoragePaths {
    pub(super) fn from_input(input: &TelemetryPaths) -> Self {
        let opt = |s: &Option<String>| s.as_deref().filter(|v| !v.trim().is_empty()).map(PathBuf::from);
        if let Some(ds) = opt(&input.data_store) {
            let synthetic = Tree { data_override: Some(ds.clone()), ..Tree::default() };
            let pick = |s: &Option<String>, d: Directory| opt(s).or_else(|| synthetic.directory(d));
            return Self {
                data_store: Some(ds),
                games: opt(&input.games),
                saves: pick(&input.saves, Directory::Saves),
                save_states: pick(&input.save_states, Directory::SaveStates),
                packages: pick(&input.packages, Directory::Packages),
                media: pick(&input.media, Directory::Media),
                artwork: pick(&input.artwork, Directory::Artwork),
                screenshots: pick(&input.screenshots, Directory::Screenshots),
                shaders: pick(&input.shaders, Directory::Shaders),
                themes: pick(&input.themes, Directory::Themes),
                cores: pick(&input.cores, Directory::Cores),
                firmware: pick(&input.firmware, Directory::Firmware),
                logs: pick(&input.logs, Directory::Logs),
                unpacked: pick(&input.unpacked, Directory::Unpacked),
                compressed: pick(&input.compressed, Directory::Compressed),
            };
        }
        if input.has_any_explicit_category() {
            return Self {
                data_store: None,
                games: opt(&input.games),
                saves: opt(&input.saves),
                save_states: opt(&input.save_states),
                packages: opt(&input.packages),
                media: opt(&input.media),
                artwork: opt(&input.artwork),
                screenshots: opt(&input.screenshots),
                shaders: opt(&input.shaders),
                themes: opt(&input.themes),
                cores: opt(&input.cores),
                firmware: opt(&input.firmware),
                logs: opt(&input.logs),
                unpacked: opt(&input.unpacked),
                compressed: opt(&input.compressed),
            };
        }
        let tree = tree::tree();
        Self {
            data_store: Some(tree.home()),
            games: None,
            saves: tree.directory(Directory::Saves),
            save_states: tree.directory(Directory::SaveStates),
            packages: tree.directory(Directory::Packages),
            media: tree.directory(Directory::Media),
            artwork: tree.directory(Directory::Artwork),
            screenshots: tree.directory(Directory::Screenshots),
            shaders: tree.directory(Directory::Shaders),
            themes: tree.directory(Directory::Themes),
            cores: tree.directory(Directory::Cores),
            firmware: tree.directory(Directory::Firmware),
            logs: tree.directory(Directory::Logs),
            unpacked: tree.directory(Directory::Unpacked),
            compressed: tree.directory(Directory::Compressed),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct CpuTickRow {
    pub(super) total: u64,
    pub(super) busy: u64,
    pub(super) iowait: u64,
}

#[derive(Clone, Debug, Default)]
pub(super) struct ProcStatSample {
    pub(super) aggregate: CpuTickRow,
    pub(super) cores: Vec<(u32, CpuTickRow)>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct ProcessSample {
    pub(super) proc_ticks: u64,
    pub(super) threads: HashMap<u32, u64>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct DrmSample {
    pub(super) clients: HashMap<String, DrmClientTicks>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct DrmClientTicks {
    pub(super) gfx_ns: Option<u64>,
    pub(super) compute_ns: Option<u64>,
    pub(super) copy_ns: Option<u64>,
}

#[derive(Default)]
pub(super) struct SamplerState {
    pub(super) at: Option<Instant>,
    pub(super) host_stat: Option<ProcStatSample>,
    pub(super) proc_stat: Option<ProcessSample>,
    pub(super) drm: Option<DrmSample>,
}

#[derive(Default)]
pub(super) struct StorageCacheState {
    pub(super) key: Option<ResolvedStoragePaths>,
    pub(super) updated_at: Option<Instant>,
    pub(super) footprint: Option<StorageFootprint>,
    pub(super) next_gen: u64,
    pub(super) active_gen: Option<u64>,
}
