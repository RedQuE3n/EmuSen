//! `SysTelemetryModel`: background 1000 ms sampler over ABI 51 `emusen_sys_telemetry_snapshot` and Galaxia directory paths.

use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use emusen_platform_client::galaxia::consts::{
    DIR_ARTWORK, DIR_COMPRESSED, DIR_CORES, DIR_FIRMWARE, DIR_HOME, DIR_LOGS, DIR_MEDIA, DIR_PACKAGES, DIR_SAVES, DIR_SAVE_STATES,
    DIR_SCREENSHOTS, DIR_SHADERS, DIR_THEMES, DIR_UNPACKED, MODEL_APP_SETTINGS,
};
use emusen_platform_client::sysinfo::{SysTelemetrySnapshot, TelemetryPaths};
use emusen_platform_client::Platform;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

/// Polling cadence in milliseconds for host and EmuSen process telemetry.
pub const EVERY_MS: i32 = 1000;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, platform_library, cxx_name = "platformLibrary", READ, WRITE = set_platform_library, NOTIFY)]
        #[qproperty(bool, active, READ, WRITE = set_active, NOTIFY)]
        #[qproperty(i32, every, READ, CONSTANT)]
        #[qproperty(bool, ready, READ, NOTIFY)]
        #[qproperty(QString, problem, READ, NOTIFY)]
        #[qproperty(QString, cpu_model, cxx_name = "cpuModel", READ, NOTIFY)]
        #[qproperty(i32, physical_cores, cxx_name = "physicalCores", READ, NOTIFY)]
        #[qproperty(i32, logical_cores, cxx_name = "logicalCores", READ, NOTIFY)]
        #[qproperty(f64, cpu_avg_mhz, cxx_name = "cpuAvgMhz", READ, NOTIFY)]
        #[qproperty(f64, cpu_max_mhz, cxx_name = "cpuMaxMhz", READ, NOTIFY)]
        #[qproperty(f64, cpu_total_pct, cxx_name = "cpuTotalPct", READ, NOTIFY)]
        #[qproperty(f64, cpu_iowait_pct, cxx_name = "cpuIowaitPct", READ, NOTIFY)]
        #[qproperty(i64, ram_used_bytes, cxx_name = "ramUsedBytes", READ, NOTIFY)]
        #[qproperty(i64, ram_total_bytes, cxx_name = "ramTotalBytes", READ, NOTIFY)]
        #[qproperty(i64, ram_available_bytes, cxx_name = "ramAvailableBytes", READ, NOTIFY)]
        #[qproperty(i64, swap_used_bytes, cxx_name = "swapUsedBytes", READ, NOTIFY)]
        #[qproperty(i64, swap_total_bytes, cxx_name = "swapTotalBytes", READ, NOTIFY)]
        #[qproperty(QString, gpu_name, cxx_name = "gpuName", READ, NOTIFY)]
        #[qproperty(QString, gpu_driver, cxx_name = "gpuDriver", READ, NOTIFY)]
        #[qproperty(f64, gpu_busy_pct, cxx_name = "gpuBusyPct", READ, NOTIFY)]
        #[qproperty(i64, gpu_vram_used_bytes, cxx_name = "gpuVramUsedBytes", READ, NOTIFY)]
        #[qproperty(i64, gpu_vram_total_bytes, cxx_name = "gpuVramTotalBytes", READ, NOTIFY)]
        #[qproperty(i64, gpu_gtt_used_bytes, cxx_name = "gpuGttUsedBytes", READ, NOTIFY)]
        #[qproperty(f64, gpu_temp_c, cxx_name = "gpuTempC", READ, NOTIFY)]
        #[qproperty(i32, proc_pid, cxx_name = "procPid", READ, NOTIFY)]
        #[qproperty(f64, proc_cpu_host_pct, cxx_name = "procCpuHostPct", READ, NOTIFY)]
        #[qproperty(f64, proc_cpu_one_core_pct, cxx_name = "procCpuOneCorePct", READ, NOTIFY)]
        #[qproperty(bool, single_core_bound, cxx_name = "singleCoreBound", READ, NOTIFY)]
        #[qproperty(i64, proc_rss_bytes, cxx_name = "procRssBytes", READ, NOTIFY)]
        #[qproperty(i64, proc_pss_bytes, cxx_name = "procPssBytes", READ, NOTIFY)]
        #[qproperty(i64, proc_private_bytes, cxx_name = "procPrivateBytes", READ, NOTIFY)]
        #[qproperty(bool, proc_gpu_available, cxx_name = "procGpuAvailable", READ, NOTIFY)]
        #[qproperty(f64, proc_gpu_gfx_pct, cxx_name = "procGpuGfxPct", READ, NOTIFY)]
        #[qproperty(i64, proc_gpu_vram_bytes, cxx_name = "procGpuVramBytes", READ, NOTIFY)]
        #[qproperty(i64, writable_storage_bytes, cxx_name = "writableStorageBytes", READ, NOTIFY)]
        #[qproperty(i64, games_library_bytes, cxx_name = "gamesLibraryBytes", READ, NOTIFY)]
        #[qproperty(bool, storage_pending, cxx_name = "storagePending", READ, NOTIFY)]
        #[qproperty(QString, summary_pill, cxx_name = "summaryPill", READ, NOTIFY)]
        #[qproperty(QString, snapshot_json, cxx_name = "snapshotJson", READ, NOTIFY)]
        type SysTelemetryModel = super::SysTelemetryRust;

        #[cxx_name = "setPlatformLibrary"]
        fn set_platform_library(self: Pin<&mut SysTelemetryModel>, path: QString);

        #[cxx_name = "setActive"]
        fn set_active(self: Pin<&mut SysTelemetryModel>, active: bool);

        #[qinvokable]
        fn read(self: Pin<&mut SysTelemetryModel>);

        #[qinvokable]
        #[cxx_name = "refreshStorage"]
        fn refresh_storage(self: Pin<&mut SysTelemetryModel>);
    }

    impl cxx_qt::Threading for SysTelemetryModel {}
}

#[derive(Default)]
struct WorkerWake {
    stop: bool,
    active: bool,
    trigger: bool,
    refresh_storage: bool,
    platform_path: String,
}

struct WorkerState {
    wake: Mutex<WorkerWake>,
    cv: Condvar,
}

pub struct SysTelemetryRust {
    platform_library: QString,
    active: bool,
    every: i32,
    ready: bool,
    problem: QString,
    cpu_model: QString,
    physical_cores: i32,
    logical_cores: i32,
    cpu_avg_mhz: f64,
    cpu_max_mhz: f64,
    cpu_total_pct: f64,
    cpu_iowait_pct: f64,
    ram_used_bytes: i64,
    ram_total_bytes: i64,
    ram_available_bytes: i64,
    swap_used_bytes: i64,
    swap_total_bytes: i64,
    gpu_name: QString,
    gpu_driver: QString,
    gpu_busy_pct: f64,
    gpu_vram_used_bytes: i64,
    gpu_vram_total_bytes: i64,
    gpu_gtt_used_bytes: i64,
    gpu_temp_c: f64,
    proc_pid: i32,
    proc_cpu_host_pct: f64,
    proc_cpu_one_core_pct: f64,
    single_core_bound: bool,
    proc_rss_bytes: i64,
    proc_pss_bytes: i64,
    proc_private_bytes: i64,
    proc_gpu_available: bool,
    proc_gpu_gfx_pct: f64,
    proc_gpu_vram_bytes: i64,
    writable_storage_bytes: i64,
    games_library_bytes: i64,
    storage_pending: bool,
    summary_pill: QString,
    snapshot_json: QString,
    worker_state: Arc<WorkerState>,
    worker: Option<JoinHandle<()>>,
    worker_alive: Arc<AtomicBool>,
}

impl Default for SysTelemetryRust {
    fn default() -> Self {
        let initial = project_telemetry_view(&SysTelemetrySnapshot::default());
        SysTelemetryRust {
            platform_library: QString::default(),
            active: true,
            every: EVERY_MS,
            ready: false,
            problem: QString::default(),
            cpu_model: QString::default(),
            physical_cores: 0,
            logical_cores: 0,
            cpu_avg_mhz: -1.0,
            cpu_max_mhz: -1.0,
            cpu_total_pct: -1.0,
            cpu_iowait_pct: -1.0,
            ram_used_bytes: 0,
            ram_total_bytes: 0,
            ram_available_bytes: 0,
            swap_used_bytes: 0,
            swap_total_bytes: 0,
            gpu_name: QString::default(),
            gpu_driver: QString::default(),
            gpu_busy_pct: -1.0,
            gpu_vram_used_bytes: -1,
            gpu_vram_total_bytes: -1,
            gpu_gtt_used_bytes: -1,
            gpu_temp_c: -1.0,
            proc_pid: 0,
            proc_cpu_host_pct: -1.0,
            proc_cpu_one_core_pct: -1.0,
            single_core_bound: false,
            proc_rss_bytes: 0,
            proc_pss_bytes: -1,
            proc_private_bytes: -1,
            proc_gpu_available: false,
            proc_gpu_gfx_pct: -1.0,
            proc_gpu_vram_bytes: -1,
            writable_storage_bytes: 0,
            games_library_bytes: -1,
            storage_pending: false,
            summary_pill: QString::default(),
            snapshot_json: QString::from(initial.to_string().as_str()),
            worker_state: Arc::new(WorkerState { wake: Mutex::new(WorkerWake { active: true, ..WorkerWake::default() }), cv: Condvar::new() }),
            worker: None,
            worker_alive: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl Drop for SysTelemetryRust {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.worker_state.wake.lock() {
            guard.stop = true;
            self.worker_state.cv.notify_all();
        }
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

/// Collects writable Galaxia directory paths and read-only Games path from `Platform`.
pub fn paths_from_platform(platform: &Platform, refresh_storage: bool) -> TelemetryPaths {
    let dir = |which| platform.directory(which).ok().flatten().map(|p| p.to_string_lossy().into_owned());
    let games = platform
        .model_load(MODEL_APP_SETTINGS, None, "appsettings.json")
        .ok()
        .flatten()
        .and_then(|doc| doc.get("RomDirectory").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned));
    TelemetryPaths {
        data_store: dir(DIR_HOME),
        games,
        saves: dir(DIR_SAVES),
        save_states: dir(DIR_SAVE_STATES),
        packages: dir(DIR_PACKAGES),
        media: dir(DIR_MEDIA),
        artwork: dir(DIR_ARTWORK),
        screenshots: dir(DIR_SCREENSHOTS),
        shaders: dir(DIR_SHADERS),
        themes: dir(DIR_THEMES),
        cores: dir(DIR_CORES),
        firmware: dir(DIR_FIRMWARE),
        logs: dir(DIR_LOGS),
        unpacked: dir(DIR_UNPACKED),
        compressed: dir(DIR_COMPRESSED),
        gpu_pci_slot: None,
        gpu_vendor: None,
        gpu_device: None,
        refresh_storage,
        async_storage: !refresh_storage,
    }
}

/// Formats byte counts concisely for telemetry bars and badges.
pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GIB {
        format!("{:.2} GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.1} MiB", b / MIB)
    } else if b >= KIB {
        format!("{:.0} KiB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

fn format_pct(pct: Option<f64>) -> String {
    pct.map_or_else(|| "N/A".to_owned(), |v| format!("{v:.1}%"))
}

fn format_clock(mhz: Option<f64>) -> String {
    mhz.map_or_else(|| "N/A".to_owned(), |m| if m >= 1000.0 { format!("{:.2} GHz", m / 1000.0) } else { format!("{m:.0} MHz") })
}

/// Formats the compact single-line telemetry summary pill shown in Desktop and Big Picture toolbars.
pub fn format_summary_pill(snap: &SysTelemetrySnapshot) -> String {
    let host_cpu = format_pct(snap.host.cpu.total_pct);
    let core_pct = format_pct(snap.process.cpu_one_core_pct);
    let rss = snap.process.memory.as_ref().map_or_else(|| "N/A".to_owned(), |m| format_bytes(m.rss_bytes));
    let vram = snap
        .process
        .gpu
        .vram_bytes
        .map(format_bytes)
        .or_else(|| snap.host.gpu.as_ref().and_then(|g| g.vram_used_bytes).map(format_bytes))
        .unwrap_or_else(|| "N/A".to_owned());
    format!("Host CPU {host_cpu} · EmuSen 1-Core {core_pct} · RSS {rss} · VRAM {vram}")
}

/// Projects a raw `SysTelemetrySnapshot` into a QML-ready JSON document containing all pre-formatted labels.
pub fn project_telemetry_view(snap: &SysTelemetrySnapshot) -> Value {
    let mem_used = snap.host.memory.as_ref().map(|m| m.used_bytes).unwrap_or(0);
    let mem_total = snap.host.memory.as_ref().map(|m| m.total_bytes).unwrap_or(0);
    let mem_pct = if mem_total > 0 { (mem_used as f64 / mem_total as f64) * 100.0 } else { 0.0 };
    let swap_used = snap.host.memory.as_ref().map(|m| m.swap_used_bytes).unwrap_or(0);
    let swap_total = snap.host.memory.as_ref().map(|m| m.swap_total_bytes).unwrap_or(0);

    let gpu_card = snap.host.gpu.as_ref();
    let gpu_label = gpu_card
        .map(|g| {
            let name = g.name.as_deref().unwrap_or(&g.card);
            match g.driver.as_deref() {
                Some(drv) if !drv.is_empty() => format!("{name} ({drv})"),
                _ => name.to_owned(),
            }
        })
        .unwrap_or_else(|| "No DRM GPU detected".to_owned());
    let gpu_vram_text = gpu_card
        .and_then(|g| match (g.vram_used_bytes, g.vram_total_bytes) {
            (Some(u), Some(t)) if t > 0 => Some(format!("{} / {}", format_bytes(u), format_bytes(t))),
            (Some(u), _) => Some(format_bytes(u)),
            _ => None,
        })
        .unwrap_or_else(|| "N/A".to_owned());
    let gpu_gtt_text = gpu_card.and_then(|g| g.gtt_used_bytes).map(format_bytes).unwrap_or_else(|| "N/A".to_owned());
    let gpu_temp_text = gpu_card.and_then(|g| g.temp_c).map_or_else(|| "N/A".to_owned(), |t| format!("{t:.0} °C"));

    let mounts: Vec<Value> = snap
        .host
        .mounts
        .iter()
        .map(|m| {
            let pct = if m.total_bytes > 0 { (m.used_bytes as f64 / m.total_bytes as f64) * 100.0 } else { 0.0 };
            json!({
                "mountpoint": m.mountpoint,
                "fsType": m.fs_type,
                "roles": m.roles.join(" · "),
                "usedText": format_bytes(m.used_bytes),
                "freeText": format_bytes(m.free_bytes),
                "totalText": format_bytes(m.total_bytes),
                "ratio": (pct / 100.0).clamp(0.0, 1.0),
                "summary": format!("{} / {} ({:.0}%)", format_bytes(m.used_bytes), format_bytes(m.total_bytes), pct),
            })
        })
        .collect();

    let cores: Vec<Value> = snap
        .host
        .cpu
        .per_core
        .iter()
        .map(|c| {
            json!({
                "id": c.id,
                "label": format!("CPU {}", c.id),
                "mhzText": format_clock(c.mhz),
                "pctText": format_pct(c.busy_pct),
                "ratio": c.busy_pct.unwrap_or(0.0).clamp(0.0, 100.0) / 100.0,
            })
        })
        .collect();

    let groups: Vec<Value> = snap
        .process
        .thread_groups
        .iter()
        .map(|(name, g)| {
            json!({
                "name": name,
                "count": g.count,
                "oneCoreText": format_pct(g.cpu_one_core_pct),
                "hostText": format_pct(g.cpu_total_host_pct),
                "ratio": g.cpu_one_core_pct.unwrap_or(0.0).clamp(0.0, 100.0) / 100.0,
            })
        })
        .collect();

    let st = &snap.process.storage;
    let cats = &st.categories;
    let storage_rows = vec![
        json!({ "label": "Saves & Save States", "bytes": cats.saves + cats.save_states, "sizeText": format_bytes(cats.saves + cats.save_states) }),
        json!({ "label": "Packages & Compressed", "bytes": cats.packages + cats.compressed, "sizeText": format_bytes(cats.packages + cats.compressed) }),
        json!({ "label": "Scraped Media & Art", "bytes": cats.media + cats.artwork + cats.screenshots, "sizeText": format_bytes(cats.media + cats.artwork + cats.screenshots) }),
        json!({ "label": "Shaders & Themes", "bytes": cats.shaders + cats.themes, "sizeText": format_bytes(cats.shaders + cats.themes) }),
        json!({ "label": "Cores, Firmware & Logs", "bytes": cats.cores + cats.firmware + cats.logs + cats.unpacked, "sizeText": format_bytes(cats.cores + cats.firmware + cats.logs + cats.unpacked) }),
    ];

    let proc_gpu_gfx = if snap.process.gpu.available { format_pct(snap.process.gpu.gfx_pct) } else { "N/A (driver lacks fdinfo)".to_owned() };
    let proc_gpu_vram = if snap.process.gpu.available {
        snap.process.gpu.vram_bytes.map(format_bytes).unwrap_or_else(|| "N/A".to_owned())
    } else {
        "N/A".to_owned()
    };

    json!({
        "summaryPill": format_summary_pill(snap),
        "labels": {
            "hostHeading": "This Machine",
            "processHeading": "EmuSen Usage",
            "cpuLabel": "Processor",
            "memLabel": "Memory",
            "gpuLabel": "Graphics",
            "storageLabel": "Storage Mounts",
            "procCpuLabel": "Process CPU",
            "singleCoreBadge": "1-Core Bound",
            "procThreadsLabel": "Thread Breakdown",
            "procMemLabel": "Process Memory",
            "procGpuLabel": "Process GPU & VRAM",
            "diskLabel": "EmuSen Disk Footprint",
            "writableTotalLabel": "Total Writable Footprint",
            "gamesRefLabel": "ROM Library (Read-Only Ref)",
            "refreshStorageLabel": "Rescan Disk"
        },
        "host": {
            "cpuModel": snap.host.cpu.model.as_deref().unwrap_or("Unknown CPU"),
            "topology": format!("{}C / {}T", snap.host.cpu.physical_cores, snap.host.cpu.logical_cores),
            "clockText": format!("Avg {} | Max {}", format_clock(snap.host.cpu.avg_mhz), format_clock(snap.host.cpu.max_mhz)),
            "cpuPctText": format_pct(snap.host.cpu.total_pct),
            "cpuRatio": snap.host.cpu.total_pct.unwrap_or(0.0).clamp(0.0, 100.0) / 100.0,
            "iowaitText": format_pct(snap.host.cpu.iowait_pct),
            "perCore": cores,
            "memText": if mem_total > 0 { format!("{} / {} ({:.0}%)", format_bytes(mem_used), format_bytes(mem_total), mem_pct) } else { "N/A".to_owned() },
            "memRatio": (mem_pct / 100.0).clamp(0.0, 1.0),
            "swapText": if swap_total > 0 { format!("Swap {} / {}", format_bytes(swap_used), format_bytes(swap_total)) } else { "Swap None".to_owned() },
            "gpuName": gpu_label,
            "gpuBusyText": format_pct(gpu_card.and_then(|g| g.busy_pct)),
            "gpuBusyRatio": gpu_card.and_then(|g| g.busy_pct).unwrap_or(0.0).clamp(0.0, 100.0) / 100.0,
            "gpuVramText": gpu_vram_text,
            "gpuGttText": gpu_gtt_text,
            "gpuTempText": gpu_temp_text,
            "mounts": mounts,
        },
        "process": {
            "pid": snap.process.pid,
            "cpuHostText": format_pct(snap.process.cpu_total_host_pct),
            "cpuOneCoreText": format_pct(snap.process.cpu_one_core_pct),
            "cpuOneCoreRatio": snap.process.cpu_one_core_pct.unwrap_or(0.0).clamp(0.0, 100.0) / 100.0,
            "singleCoreBound": snap.process.single_core_bound,
            "threadGroups": groups,
            "rssText": snap.process.memory.as_ref().map_or_else(|| "N/A".to_owned(), |m| format_bytes(m.rss_bytes)),
            "pssText": snap.process.memory.as_ref().and_then(|m| m.pss_bytes).map(format_bytes).unwrap_or_else(|| "N/A".to_owned()),
            "privateText": snap.process.memory.as_ref().and_then(|m| m.private_bytes).map(format_bytes).unwrap_or_else(|| "N/A".to_owned()),
            "gpuAvailable": snap.process.gpu.available,
            "gpuGfxText": proc_gpu_gfx,
            "gpuVramText": proc_gpu_vram,
            "writableTotalText": format_bytes(st.writable_total_bytes),
            "gamesRefText": st.games_library_bytes.map(format_bytes).unwrap_or_else(|| "Not configured".to_owned()),
            "storagePending": st.pending,
            "storageRows": storage_rows,
        }
    })
}

fn sample_once(platform: &Platform, cached_paths: &mut Option<TelemetryPaths>, refresh_storage: bool) -> Result<SysTelemetrySnapshot, String> {
    if cached_paths.is_none() || refresh_storage {
        *cached_paths = Some(paths_from_platform(platform, refresh_storage));
    } else if let Some(paths) = cached_paths.as_mut() {
        paths.refresh_storage = false;
        paths.async_storage = true;
    }
    platform.sys_telemetry_snapshot(cached_paths.as_ref()).map_err(|e| e.to_string())
}

impl qobject::SysTelemetryModel {
    fn ensure_worker(mut self: Pin<&mut Self>) {
        if self.worker_alive.load(Ordering::Relaxed) || self.platform_library.is_empty() {
            return;
        }
        let state = self.worker_state.clone();
        let alive = self.worker_alive.clone();
        alive.store(true, Ordering::Relaxed);
        let queue = self.qt_thread();
        let handle = std::thread::spawn(move || {
            let mut loaded_path = String::new();
            let mut platform: Option<Arc<Platform>> = None;
            let mut cached_paths: Option<TelemetryPaths> = None;
            loop {
                let (stop, active, refresh_storage, path) = {
                    let mut guard = state.wake.lock().unwrap_or_else(PoisonError::into_inner);
                    while !guard.stop && !guard.trigger && (!guard.active || guard.platform_path.is_empty()) {
                        guard = state.cv.wait(guard).unwrap_or_else(PoisonError::into_inner);
                    }
                    let refresh = std::mem::take(&mut guard.refresh_storage);
                    guard.trigger = false;
                    (guard.stop, guard.active, refresh, guard.platform_path.clone())
                };
                if stop {
                    break;
                }
                if path != loaded_path {
                    loaded_path = path.clone();
                    platform = if path.is_empty() { None } else { Platform::load(&path).ok() };
                    cached_paths = None;
                }
                if let Some(ref plat) = platform {
                    let outcome = sample_once(plat, &mut cached_paths, refresh_storage);
                    let _ = queue.queue(move |model| model.apply_sample(outcome));
                }
                let guard = state.wake.lock().unwrap_or_else(PoisonError::into_inner);
                if guard.stop {
                    break;
                }
                if !guard.trigger && active {
                    let _ = state.cv.wait_timeout(guard, Duration::from_millis(EVERY_MS as u64)).unwrap_or_else(PoisonError::into_inner);
                }
            }
            alive.store(false, Ordering::Relaxed);
        });
        self.as_mut().rust_mut().worker = Some(handle);
    }

    fn wake_worker(&self, trigger: bool, refresh_storage: bool) {
        if let Ok(mut guard) = self.worker_state.wake.lock() {
            guard.active = self.active;
            guard.platform_path = self.platform_library.to_string();
            if trigger {
                guard.trigger = true;
            }
            if refresh_storage {
                guard.refresh_storage = true;
            }
            self.worker_state.cv.notify_all();
        }
    }

    fn set_platform_library(mut self: Pin<&mut Self>, path: QString) {
        if self.platform_library != path {
            self.as_mut().rust_mut().platform_library = path;
            self.as_mut().platform_library_changed();
            self.as_mut().wake_worker(true, false);
            self.as_mut().ensure_worker();
        }
    }

    fn set_active(mut self: Pin<&mut Self>, active: bool) {
        if self.active != active {
            self.as_mut().rust_mut().active = active;
            self.as_mut().active_changed();
            self.as_mut().wake_worker(active, false);
            if active {
                self.as_mut().ensure_worker();
            }
        }
    }

    pub fn read(mut self: Pin<&mut Self>) {
        self.as_mut().wake_worker(true, false);
        self.as_mut().ensure_worker();
    }

    pub fn refresh_storage(mut self: Pin<&mut Self>) {
        self.as_mut().wake_worker(true, true);
        self.as_mut().ensure_worker();
    }

    fn apply_sample(mut self: Pin<&mut Self>, outcome: Result<SysTelemetrySnapshot, String>) {
        match outcome {
            Ok(snap) => {
                if !self.problem.is_empty() {
                    self.as_mut().rust_mut().problem = QString::default();
                    self.as_mut().problem_changed();
                }
                let view = project_telemetry_view(&snap);
                let pill = view["summaryPill"].as_str().unwrap_or_default().to_owned();
                let mem = snap.host.memory.as_ref();
                let gpu = snap.host.gpu.as_ref();
                let pmem = snap.process.memory.as_ref();
                {
                    let mut r = self.as_mut().rust_mut();
                    r.ready = true;
                    r.cpu_model = QString::from(snap.host.cpu.model.as_deref().unwrap_or(""));
                    r.physical_cores = snap.host.cpu.physical_cores as i32;
                    r.logical_cores = snap.host.cpu.logical_cores as i32;
                    r.cpu_avg_mhz = snap.host.cpu.avg_mhz.unwrap_or(-1.0);
                    r.cpu_max_mhz = snap.host.cpu.max_mhz.unwrap_or(-1.0);
                    r.cpu_total_pct = snap.host.cpu.total_pct.unwrap_or(-1.0);
                    r.cpu_iowait_pct = snap.host.cpu.iowait_pct.unwrap_or(-1.0);
                    r.ram_used_bytes = mem.map_or(0, |m| m.used_bytes as i64);
                    r.ram_total_bytes = mem.map_or(0, |m| m.total_bytes as i64);
                    r.ram_available_bytes = mem.map_or(0, |m| m.available_bytes as i64);
                    r.swap_used_bytes = mem.map_or(0, |m| m.swap_used_bytes as i64);
                    r.swap_total_bytes = mem.map_or(0, |m| m.swap_total_bytes as i64);
                    r.gpu_name = QString::from(gpu.and_then(|g| g.name.as_deref()).unwrap_or(""));
                    r.gpu_driver = QString::from(gpu.and_then(|g| g.driver.as_deref()).unwrap_or(""));
                    r.gpu_busy_pct = gpu.and_then(|g| g.busy_pct).unwrap_or(-1.0);
                    r.gpu_vram_used_bytes = gpu.and_then(|g| g.vram_used_bytes).map_or(-1, |v| v as i64);
                    r.gpu_vram_total_bytes = gpu.and_then(|g| g.vram_total_bytes).map_or(-1, |v| v as i64);
                    r.gpu_gtt_used_bytes = gpu.and_then(|g| g.gtt_used_bytes).map_or(-1, |v| v as i64);
                    r.gpu_temp_c = gpu.and_then(|g| g.temp_c).unwrap_or(-1.0);
                    r.proc_pid = snap.process.pid as i32;
                    r.proc_cpu_host_pct = snap.process.cpu_total_host_pct.unwrap_or(-1.0);
                    r.proc_cpu_one_core_pct = snap.process.cpu_one_core_pct.unwrap_or(-1.0);
                    r.single_core_bound = snap.process.single_core_bound;
                    r.proc_rss_bytes = pmem.map_or(0, |m| m.rss_bytes as i64);
                    r.proc_pss_bytes = pmem.and_then(|m| m.pss_bytes).map_or(-1, |v| v as i64);
                    r.proc_private_bytes = pmem.and_then(|m| m.private_bytes).map_or(-1, |v| v as i64);
                    r.proc_gpu_available = snap.process.gpu.available;
                    r.proc_gpu_gfx_pct = snap.process.gpu.gfx_pct.unwrap_or(-1.0);
                    r.proc_gpu_vram_bytes = snap.process.gpu.vram_bytes.map_or(-1, |v| v as i64);
                    r.writable_storage_bytes = snap.process.storage.writable_total_bytes as i64;
                    r.games_library_bytes = snap.process.storage.games_library_bytes.map_or(-1, |v| v as i64);
                    r.storage_pending = snap.process.storage.pending;
                    r.summary_pill = QString::from(pill.as_str());
                    r.snapshot_json = QString::from(view.to_string().as_str());
                }
                self.as_mut().ready_changed();
                self.as_mut().cpu_model_changed();
                self.as_mut().physical_cores_changed();
                self.as_mut().logical_cores_changed();
                self.as_mut().cpu_avg_mhz_changed();
                self.as_mut().cpu_max_mhz_changed();
                self.as_mut().cpu_total_pct_changed();
                self.as_mut().cpu_iowait_pct_changed();
                self.as_mut().ram_used_bytes_changed();
                self.as_mut().ram_total_bytes_changed();
                self.as_mut().ram_available_bytes_changed();
                self.as_mut().swap_used_bytes_changed();
                self.as_mut().swap_total_bytes_changed();
                self.as_mut().gpu_name_changed();
                self.as_mut().gpu_driver_changed();
                self.as_mut().gpu_busy_pct_changed();
                self.as_mut().gpu_vram_used_bytes_changed();
                self.as_mut().gpu_vram_total_bytes_changed();
                self.as_mut().gpu_gtt_used_bytes_changed();
                self.as_mut().gpu_temp_c_changed();
                self.as_mut().proc_pid_changed();
                self.as_mut().proc_cpu_host_pct_changed();
                self.as_mut().proc_cpu_one_core_pct_changed();
                self.as_mut().single_core_bound_changed();
                self.as_mut().proc_rss_bytes_changed();
                self.as_mut().proc_pss_bytes_changed();
                self.as_mut().proc_private_bytes_changed();
                self.as_mut().proc_gpu_available_changed();
                self.as_mut().proc_gpu_gfx_pct_changed();
                self.as_mut().proc_gpu_vram_bytes_changed();
                self.as_mut().writable_storage_bytes_changed();
                self.as_mut().games_library_bytes_changed();
                self.as_mut().storage_pending_changed();
                self.as_mut().summary_pill_changed();
                self.as_mut().snapshot_json_changed();
            }
            Err(words) => {
                let next = QString::from(words.as_str());
                if self.problem != next {
                    self.as_mut().rust_mut().problem = next;
                    self.as_mut().problem_changed();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use emusen_platform_client::sysinfo::{HostCpu, HostGpu, HostMemory, ProcessGpuUsage, ProcessMemory, ProcessTelemetry, StorageCategories, StorageFootprint};

    #[test]
    fn telemetry_projection_formats_host_process_and_storage_cleanly() {
        let mut snap = SysTelemetrySnapshot::default();
        snap.schema = 1;
        snap.host.cpu = HostCpu { model: Some("Ryzen 7".into()), physical_cores: 8, logical_cores: 16, avg_mhz: Some(4200.0), max_mhz: Some(5400.0), total_pct: Some(18.4), iowait_pct: Some(0.5), per_core: vec![] };
        snap.host.memory = Some(HostMemory { total_bytes: 32 * 1024 * 1024 * 1024, used_bytes: 12 * 1024 * 1024 * 1024, ..Default::default() });
        snap.host.gpu = Some(HostGpu { card: "card0".into(), driver: Some("amdgpu".into()), name: Some("RX 6800".into()), busy_pct: Some(14.0), vram_used_bytes: Some(512 * 1024 * 1024), vram_total_bytes: Some(16 * 1024 * 1024 * 1024), temp_c: Some(46.0), ..Default::default() });
        snap.process = ProcessTelemetry {
            pid: 1234,
            cpu_total_host_pct: Some(6.25),
            cpu_one_core_pct: Some(95.0),
            single_core_bound: true,
            memory: Some(ProcessMemory { rss_bytes: 256 * 1024 * 1024, pss_bytes: Some(210 * 1024 * 1024), private_bytes: Some(190 * 1024 * 1024), swap_bytes: None }),
            gpu: ProcessGpuUsage { available: false, ..Default::default() },
            storage: StorageFootprint {
                categories: StorageCategories { saves: 2048, save_states: 4096, ..Default::default() },
                writable_total_bytes: 6144,
                games_library_bytes: Some(10 * 1024 * 1024 * 1024),
                ..Default::default()
            },
            ..Default::default()
        };
        let view = project_telemetry_view(&snap);
        assert_eq!(view["host"]["topology"], "8C / 16T");
        assert_eq!(view["process"]["singleCoreBound"], true);
        assert_eq!(view["process"]["gpuGfxText"], "N/A (driver lacks fdinfo)");
        assert_eq!(view["process"]["writableTotalText"], "6 KiB");
        assert_eq!(view["process"]["gamesRefText"], "10.00 GiB");
    }
}
