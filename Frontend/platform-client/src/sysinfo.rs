//! Safe wrapper for ABI 51 `emusen_sys_telemetry_snapshot` (host hardware and EmuSen process telemetry).

use crate::error::Result;
use crate::out::{json, to_json};
use crate::platform::Platform;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Optional directory overrides and options serialized as `paths_json` for `emusen_sys_telemetry_snapshot`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TelemetryPaths {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_store: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub games: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saves: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub save_states: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub packages: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artwork: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screenshots: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shaders: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub themes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cores: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub firmware: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logs: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unpacked: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compressed: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gpu_pci_slot: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gpu_vendor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gpu_device: Option<String>,
    pub refresh_storage: bool,
    pub async_storage: bool,
}

/// Complete host hardware and EmuSen process telemetry snapshot.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SysTelemetrySnapshot {
    pub schema: u32,
    pub host: HostTelemetry,
    pub process: ProcessTelemetry,
}

/// Host CPU, memory, GPU, and storage mount telemetry.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HostTelemetry {
    pub cpu: HostCpu,
    pub memory: Option<HostMemory>,
    pub gpu: Option<HostGpu>,
    pub gpus: Vec<HostGpu>,
    pub mounts: Vec<HostMount>,
}

/// Host CPU topology, clocks, and utilization.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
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

/// Per-logical-core frequency and utilization.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CpuCoreInfo {
    pub id: u32,
    pub mhz: Option<f64>,
    pub max_mhz: Option<f64>,
    pub busy_pct: Option<f64>,
    pub iowait_pct: Option<f64>,
}

/// Host RAM and swap counters in bytes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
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

/// Host GPU telemetry read from DRM sysfs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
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

/// Deduplicated filesystem mount entry.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HostMount {
    pub mountpoint: String,
    pub fs_type: String,
    pub roles: Vec<String>,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub free_bytes: u64,
}

/// EmuSen process CPU, threads, RAM, DRM GPU, and Galaxia storage footprint.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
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

/// Single process thread utilization and functional group.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThreadInfo {
    pub tid: u32,
    pub comm: String,
    pub group: String,
    pub cpu_one_core_pct: Option<f64>,
    pub cpu_total_host_pct: Option<f64>,
}

/// Aggregate thread count and CPU utilization per functional group.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThreadGroupUsage {
    pub count: u32,
    pub cpu_one_core_pct: Option<f64>,
    pub cpu_total_host_pct: Option<f64>,
}

/// Process memory counters in bytes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProcessMemory {
    pub rss_bytes: u64,
    pub pss_bytes: Option<u64>,
    pub private_bytes: Option<u64>,
    pub swap_bytes: Option<u64>,
}

/// Per-process DRM fdinfo GPU utilization and VRAM/GTT allocations.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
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
#[serde(default)]
pub struct StorageFootprint {
    pub pending: bool,
    pub stale: bool,
    pub categories: StorageCategories,
    pub writable_total_bytes: u64,
    pub games_library_bytes: Option<u64>,
}

/// Byte counts per writable Galaxia directory category.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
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

impl Platform {
    /// Captures a host and EmuSen process telemetry snapshot using optional typed directory overrides.
    pub fn sys_telemetry_snapshot(&self, paths: Option<&TelemetryPaths>) -> Result<SysTelemetrySnapshot> {
        let encoded = paths.map(to_json);
        self.sys_telemetry_snapshot_raw(encoded.as_deref())
    }

    /// Captures a host and EmuSen process telemetry snapshot from an optional raw `paths_json` string.
    pub fn sys_telemetry_snapshot_raw(&self, paths_json: Option<&str>) -> Result<SysTelemetrySnapshot> {
        let (ptr, len) = paths_json.map_or((std::ptr::null(), 0), |s| (s.as_ptr(), s.len()));
        let bytes = self
            .read(|out, out_len| unsafe { self.lib.emusen_sys_telemetry_snapshot(ptr, len, out, out_len) })?
            .unwrap_or_default();
        json("sys_telemetry_snapshot", &bytes)
    }
}
