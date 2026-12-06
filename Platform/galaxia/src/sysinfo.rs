//! Host hardware and process telemetry sampled from Linux procfs/sysfs and Galaxia's tree.

mod host;
mod process;
mod storage;
mod types;
#[cfg(test)]
mod tests;

pub use types::{
    CpuCoreInfo, HostCpu, HostGpu, HostMemory, HostMount, HostTelemetry, ProcessGpuUsage, ProcessMemory,
    ProcessTelemetry, StorageCategories, StorageFootprint, SysTelemetrySnapshot, TelemetryPaths, ThreadGroupUsage,
    ThreadInfo,
};

use host::{build_host_cpu, parse_meminfo, read_drm_gpus, read_host_mounts, read_proc_stat};
use process::{build_process_telemetry, read_drm_fdinfo_raw, read_process_sample};
use storage::{resolve_storage_footprint_in, spawn_global_storage_refresh};
use types::{ResolvedStoragePaths, SamplerState, StorageCacheState};
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const COLD_CPU_SAMPLE_DELAY: Duration = Duration::from_millis(40);

static SAMPLER: OnceLock<Mutex<SamplerState>> = OnceLock::new();
static STORAGE_CACHE: OnceLock<Mutex<StorageCacheState>> = OnceLock::new();

fn sampler_lock() -> &'static Mutex<SamplerState> {
    SAMPLER.get_or_init(|| Mutex::new(SamplerState::default()))
}

pub(self) fn storage_lock() -> &'static Mutex<StorageCacheState> {
    STORAGE_CACHE.get_or_init(|| Mutex::new(StorageCacheState::default()))
}

/// Captures a live telemetry snapshot using the shared incremental sampler and cached storage walk.
pub fn snapshot(paths: &TelemetryPaths) -> SysTelemetrySnapshot {
    snapshot_with_roots(paths, Path::new("/proc"), Path::new("/sys"), COLD_CPU_SAMPLE_DELAY)
}

fn snapshot_with_roots(paths: &TelemetryPaths, proc_root: &Path, sys_root: &Path, cold_delay: Duration) -> SysTelemetrySnapshot {
    let resolved_paths = ResolvedStoragePaths::from_input(paths);
    let storage = resolve_storage_footprint_in(storage_lock(), &resolved_paths, paths.refresh_storage, paths.async_storage, spawn_global_storage_refresh);
    let mut state = sampler_lock().lock().unwrap_or_else(|p| p.into_inner());
    if state.at.is_none() && !cold_delay.is_zero() {
        let first_host = read_proc_stat(&proc_root.join("stat"));
        let first_proc = read_process_sample(&proc_root.join("self"));
        let first_drm = read_drm_fdinfo_raw(&proc_root.join("self")).sample;
        state.at = Some(Instant::now());
        state.host_stat = first_host;
        state.proc_stat = Some(first_proc);
        state.drm = Some(first_drm);
        drop(state);
        std::thread::sleep(cold_delay);
        state = sampler_lock().lock().unwrap_or_else(|p| p.into_inner());
    }
    sample_into_state_with_storage(&mut state, paths, &resolved_paths, proc_root, sys_root, storage)
}

#[cfg(test)]
fn sample_into_state(state: &mut SamplerState, paths: &TelemetryPaths, proc_root: &Path, sys_root: &Path, cache: &Mutex<StorageCacheState>) -> SysTelemetrySnapshot {
    let resolved_paths = ResolvedStoragePaths::from_input(paths);
    let storage = resolve_storage_footprint_in(cache, &resolved_paths, paths.refresh_storage, paths.async_storage, |_, _, _| {});
    sample_into_state_with_storage(state, paths, &resolved_paths, proc_root, sys_root, storage)
}

fn sample_into_state_with_storage(
    state: &mut SamplerState,
    paths: &TelemetryPaths,
    resolved_paths: &ResolvedStoragePaths,
    proc_root: &Path,
    sys_root: &Path,
    storage: StorageFootprint,
) -> SysTelemetrySnapshot {
    let curr_host = read_proc_stat(&proc_root.join("stat"));
    let curr_proc = read_process_sample(&proc_root.join("self"));
    let curr_drm_raw = read_drm_fdinfo_raw(&proc_root.join("self"));
    let now = Instant::now();
    let wall_ns = state.at.map(|prev| now.saturating_duration_since(prev).as_nanos() as u64).unwrap_or(0);
    let host_delta = match (&state.host_stat, &curr_host) {
        (Some(prev), Some(curr)) => Some(curr.aggregate.total.saturating_sub(prev.aggregate.total)),
        _ => None,
    };

    let cpu = build_host_cpu(proc_root, sys_root, state.host_stat.as_ref(), curr_host.as_ref());
    let memory = std::fs::read_to_string(proc_root.join("meminfo")).ok().and_then(|s| parse_meminfo(&s));
    let (gpu, gpus) = read_drm_gpus(
        &sys_root.join("class/drm"),
        paths.gpu_pci_slot.as_deref(),
        paths.gpu_vendor.as_deref(),
        paths.gpu_device.as_deref(),
    );
    let mounts = read_host_mounts(&proc_root.join("self/mountinfo"), resolved_paths);
    let process = build_process_telemetry(
        proc_root,
        cpu.logical_cores,
        host_delta,
        wall_ns,
        state.proc_stat.as_ref(),
        &curr_proc,
        state.drm.as_ref(),
        &curr_drm_raw,
        storage,
    );

    state.at = Some(now);
    if curr_host.is_some() {
        state.host_stat = curr_host;
    }
    state.proc_stat = Some(curr_proc);
    state.drm = Some(curr_drm_raw.sample);

    SysTelemetrySnapshot { schema: 1, host: HostTelemetry { cpu, memory, gpu, gpus, mounts }, process }
}
