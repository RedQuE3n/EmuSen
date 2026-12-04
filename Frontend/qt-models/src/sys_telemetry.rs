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
use std::time::{Duration, Instant};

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
            active: false,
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
            worker_state: Arc::new(WorkerState { wake: Mutex::new(WorkerWake::default()), cv: Condvar::new() }),
            worker: None,
            worker_alive: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl Drop for SysTelemetryRust {
    fn drop(&mut self) {
        let mut guard = self.worker_state.wake.lock().unwrap_or_else(PoisonError::into_inner);
        guard.stop = true;
        self.worker_state.cv.notify_all();
        drop(guard);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

/// Collects writable Galaxia directory paths and read-only Games path from `Platform`.
pub fn paths_from_platform(platform: &Platform, refresh_storage: bool) -> TelemetryPaths {
    let mut paths = TelemetryPaths::default();
    let dir_map = [
        ("data_store", DIR_HOME),
        ("saves", DIR_SAVES),
        ("save_states", DIR_SAVE_STATES),
        ("packages", DIR_PACKAGES),
        ("media", DIR_MEDIA),
        ("artwork", DIR_ARTWORK),
        ("screenshots", DIR_SCREENSHOTS),
        ("shaders", DIR_SHADERS),
        ("themes", DIR_THEMES),
        ("cores", DIR_CORES),
        ("firmware", DIR_FIRMWARE),
        ("logs", DIR_LOGS),
        ("unpacked", DIR_UNPACKED),
        ("compressed", DIR_COMPRESSED),
    ];
    for (key, which) in dir_map {
        if let Ok(Some(p)) = platform.directory(which) {
            paths.set_dir(key, &p.to_string_lossy());
        }
    }
    if let Ok(Some(doc)) = platform.model_load(MODEL_APP_SETTINGS, None, "appsettings.json") {
        if let Some(games) = doc.get("RomDirectory").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
            paths.set_dir("games", games);
        }
    }
    paths.set_storage_flags(refresh_storage, !refresh_storage);
    paths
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
    let host_cpu = format_pct(snap.cpu()["total_pct"].as_f64());
    let core_pct = format_pct(snap.process()["cpu_one_core_pct"].as_f64());
    let rss = snap.process_memory().and_then(|m| m["rss_bytes"].as_u64()).map_or_else(|| "N/A".to_owned(), format_bytes);
    let vram = snap
        .process_gpu()
        .get("vram_bytes")
        .and_then(Value::as_u64)
        .or_else(|| snap.host_gpu().and_then(|g| g["vram_used_bytes"].as_u64()))
        .map_or_else(|| "N/A".to_owned(), format_bytes);
    format!("Host CPU {host_cpu} · EmuSen 1-Core {core_pct} · RSS {rss} · VRAM {vram}")
}

/// Formats a concise telemetry pill (`CPU <x>% · <y> MiB`) for compact headers without truncation.
pub fn format_compact_pill(snap: &SysTelemetrySnapshot) -> String {
    let host_cpu = format_pct(snap.cpu()["total_pct"].as_f64());
    let rss = snap.process_memory().and_then(|m| m["rss_bytes"].as_u64()).map_or_else(|| "N/A".to_owned(), format_bytes);
    format!("CPU {host_cpu} · {rss}")
}

/// Projects a raw `SysTelemetrySnapshot` into a QML-ready JSON document containing all pre-formatted labels.
pub fn project_telemetry_view(snap: &SysTelemetrySnapshot) -> Value {
    let hmem = snap.host_memory();
    let mem_used = hmem.and_then(|m| m["used_bytes"].as_u64()).unwrap_or(0);
    let mem_total = hmem.and_then(|m| m["total_bytes"].as_u64()).unwrap_or(0);
    let mem_pct = if mem_total > 0 { (mem_used as f64 / mem_total as f64) * 100.0 } else { 0.0 };
    let swap_used = hmem.and_then(|m| m["swap_used_bytes"].as_u64()).unwrap_or(0);
    let swap_total = hmem.and_then(|m| m["swap_total_bytes"].as_u64()).unwrap_or(0);

    let gpu_card = snap.host_gpu();
    let gpu_label = gpu_card
        .map(|g| {
            let name = g["name"].as_str().or_else(|| g["card"].as_str()).unwrap_or("GPU");
            match g["driver"].as_str() {
                Some(drv) if !drv.is_empty() => format!("{name} ({drv})"),
                _ => name.to_owned(),
            }
        })
        .unwrap_or_else(|| "No DRM GPU detected".to_owned());
    let gpu_vram_text = gpu_card
        .and_then(|g| match (g["vram_used_bytes"].as_u64(), g["vram_total_bytes"].as_u64()) {
            (Some(u), Some(t)) if t > 0 => Some(format!("VRAM {} / {}", format_bytes(u), format_bytes(t))),
            (Some(u), _) => Some(format!("VRAM {}", format_bytes(u))),
            _ => None,
        })
        .unwrap_or_else(|| "VRAM N/A".to_owned());
    let gpu_gtt_text = gpu_card.and_then(|g| g["gtt_used_bytes"].as_u64()).map(format_bytes).unwrap_or_else(|| "N/A".to_owned());
    let gpu_temp_text = gpu_card.and_then(|g| g["temp_c"].as_f64()).map_or_else(|| "N/A".to_owned(), |t| format!("{t:.0} °C"));

    let mounts: Vec<Value> = snap
        .mounts()
        .iter()
        .map(|m| {
            let used = m["used_bytes"].as_u64().unwrap_or(0);
            let total = m["total_bytes"].as_u64().unwrap_or(0);
            let free = m["free_bytes"].as_u64().unwrap_or(0);
            let pct = if total > 0 { (used as f64 / total as f64) * 100.0 } else { 0.0 };
            let roles = m["roles"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" · ")).unwrap_or_default();
            json!({
                "mountpoint": m["mountpoint"].as_str().unwrap_or(""),
                "fsType": m["fs_type"].as_str().unwrap_or(""),
                "roles": roles,
                "usedText": format_bytes(used),
                "freeText": format_bytes(free),
                "totalText": format_bytes(total),
                "ratio": (pct / 100.0).clamp(0.0, 1.0),
                "summary": format!("{} / {} ({:.0}%)", format_bytes(used), format_bytes(total), pct),
            })
        })
        .collect();

    let cores: Vec<Value> = snap
        .per_core()
        .iter()
        .map(|c| {
            let id = c["id"].as_u64().unwrap_or(0);
            let mhz = c["mhz"].as_f64();
            let busy = c["busy_pct"].as_f64();
            json!({
                "id": id,
                "label": format!("CPU {id}"),
                "mhzText": format_clock(mhz),
                "pctText": format_pct(busy),
                "summary": format!("C{id}: {} @ {}", format_pct(busy), format_clock(mhz)),
                "ratio": busy.unwrap_or(0.0).clamp(0.0, 100.0) / 100.0,
            })
        })
        .collect();

    let groups: Vec<Value> = snap
        .thread_groups()
        .map(|map| {
            map.iter()
                .map(|(name, g)| {
                    let one = g["cpu_one_core_pct"].as_f64();
                    let host = g["cpu_total_host_pct"].as_f64();
                    let count = g["count"].as_u64().unwrap_or(0);
                    json!({
                        "name": name,
                        "count": count,
                        "oneCoreText": format_pct(one),
                        "hostText": format_pct(host),
                        "summary": format!("{name} ({count}): {}", format_pct(one)),
                        "ratio": one.unwrap_or(0.0).clamp(0.0, 100.0) / 100.0,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let cat = |name| snap.storage_category(name);
    let saves_sum = cat("saves") + cat("save_states");
    let pkg_sum = cat("packages") + cat("compressed");
    let media_sum = cat("media") + cat("artwork") + cat("screenshots");
    let look_sum = cat("shaders") + cat("themes");
    let sys_sum = cat("cores") + cat("firmware") + cat("logs") + cat("unpacked");
    let storage_rows = vec![
        json!({ "label": "Saves & Save States", "bytes": saves_sum, "sizeText": format_bytes(saves_sum) }),
        json!({ "label": "Packages & Compressed", "bytes": pkg_sum, "sizeText": format_bytes(pkg_sum) }),
        json!({ "label": "Scraped Media & Art", "bytes": media_sum, "sizeText": format_bytes(media_sum) }),
        json!({ "label": "Shaders & Themes", "bytes": look_sum, "sizeText": format_bytes(look_sum) }),
        json!({ "label": "Cores, Firmware & Logs", "bytes": sys_sum, "sizeText": format_bytes(sys_sum) }),
    ];

    let pgpu = snap.process_gpu();
    let proc_gpu_avail = pgpu["available"].as_bool().unwrap_or(false);
    let proc_gpu_gfx = if proc_gpu_avail { format_pct(pgpu["gfx_pct"].as_f64()) } else { "N/A (driver lacks fdinfo)".to_owned() };
    let proc_gpu_vram = if proc_gpu_avail { pgpu["vram_bytes"].as_u64().map_or_else(|| "N/A".to_owned(), format_bytes) } else { "N/A".to_owned() };

    let cpu = snap.cpu();
    let proc_obj = snap.process();
    let pmem = snap.process_memory();
    let st = snap.storage();
    let phys_cores = cpu["physical_cores"].as_u64().unwrap_or(0);
    let log_cores = cpu["logical_cores"].as_u64().unwrap_or(0);
    let cpu_total = cpu["total_pct"].as_f64();
    let cpu_one = proc_obj["cpu_one_core_pct"].as_f64();
    let writable_total = st["writable_total_bytes"].as_u64().unwrap_or(0);

    json!({
        "summaryPill": format_summary_pill(snap),
        "compactPill": format_compact_pill(snap),
        "labels": {
            "hostHeading": "This Machine",
            "processHeading": "EmuSen Usage",
            "cpuLabel": "Processor",
            "perCoreHeading": "Logical Cores",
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
            "cpuModel": cpu["model"].as_str().unwrap_or("Unknown CPU"),
            "topology": format!("{phys_cores}C / {log_cores}T"),
            "clockText": format!("Avg {} | Max {}", format_clock(cpu["avg_mhz"].as_f64()), format_clock(cpu["max_mhz"].as_f64())),
            "cpuPctText": format_pct(cpu_total),
            "cpuRatio": cpu_total.unwrap_or(0.0).clamp(0.0, 100.0) / 100.0,
            "iowaitText": format_pct(cpu["iowait_pct"].as_f64()),
            "perCore": cores,
            "memText": if mem_total > 0 { format!("{} / {} ({:.0}%)", format_bytes(mem_used), format_bytes(mem_total), mem_pct) } else { "N/A".to_owned() },
            "memRatio": (mem_pct / 100.0).clamp(0.0, 1.0),
            "swapText": if swap_total > 0 { format!("Swap {} / {}", format_bytes(swap_used), format_bytes(swap_total)) } else { "Swap None".to_owned() },
            "gpuName": gpu_label,
            "gpuBusyText": format_pct(gpu_card.and_then(|g| g["busy_pct"].as_f64())),
            "gpuBusyRatio": gpu_card.and_then(|g| g["busy_pct"].as_f64()).unwrap_or(0.0).clamp(0.0, 100.0) / 100.0,
            "gpuVramText": gpu_vram_text,
            "gpuGttText": gpu_gtt_text,
            "gpuTempText": gpu_temp_text,
            "mounts": mounts,
        },
        "process": {
            "pid": snap.pid(),
            "cpuHostText": format!("Host {}", format_pct(proc_obj["cpu_total_host_pct"].as_f64())),
            "cpuOneCoreText": format!("1-Core {}", format_pct(cpu_one)),
            "cpuOneCoreRatio": cpu_one.unwrap_or(0.0).clamp(0.0, 100.0) / 100.0,
            "singleCoreBound": proc_obj["single_core_bound"].as_bool().unwrap_or(false),
            "threadGroups": groups,
            "rssText": pmem.and_then(|m| m["rss_bytes"].as_u64()).map_or_else(|| "N/A".to_owned(), |v| format!("RSS {}", format_bytes(v))),
            "pssText": pmem.and_then(|m| m["pss_bytes"].as_u64()).map_or_else(|| "PSS N/A".to_owned(), |v| format!("PSS {}", format_bytes(v))),
            "privateText": pmem.and_then(|m| m["private_bytes"].as_u64()).map_or_else(|| "Priv N/A".to_owned(), |v| format!("Priv {}", format_bytes(v))),
            "gpuAvailable": proc_gpu_avail,
            "gpuGfxText": proc_gpu_gfx,
            "gpuVramText": proc_gpu_vram,
            "writableTotalText": format_bytes(writable_total),
            "gamesRefText": snap.games_library_bytes().map_or_else(|| "Not configured".to_owned(), format_bytes),
            "storagePending": st["pending"].as_bool().unwrap_or(false),
            "storageRows": storage_rows,
        }
    })
}

fn sample_once(platform: &Platform, cached_paths: &mut Option<TelemetryPaths>, refresh_storage: bool) -> Result<SysTelemetrySnapshot, String> {
    if cached_paths.is_none() || refresh_storage {
        *cached_paths = Some(paths_from_platform(platform, refresh_storage));
    } else if let Some(paths) = cached_paths.as_mut() {
        paths.set_storage_flags(false, true);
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
        let handle = emusen_platform_client::diag::spawn_comm("emu-sysinfo", "sys-telemetry-sampler", emusen_platform_client::diag::ThreadRole::TelemetrySampler, move || {
            let mut loaded_path = String::new();
            let mut platform: Option<Arc<Platform>> = None;
            let mut cached_paths: Option<TelemetryPaths> = None;
            loop {
                let (stop, refresh_storage, path) = {
                    let mut guard = state.wake.lock().unwrap_or_else(PoisonError::into_inner);
                    while !guard.stop && !guard.trigger && (!guard.active || guard.platform_path.is_empty()) {
                        guard = state.cv.wait(guard).unwrap_or_else(PoisonError::into_inner);
                    }
                    let refresh = std::mem::take(&mut guard.refresh_storage);
                    guard.trigger = false;
                    (guard.stop, refresh, guard.platform_path.clone())
                };
                if stop {
                    break;
                }
                if path != loaded_path {
                    loaded_path = path.clone();
                    cached_paths = None;
                    platform = if path.is_empty() {
                        None
                    } else {
                        match Platform::load(&path) {
                            Ok(p) => Some(p),
                            Err(err) => {
                                let msg = err.to_string();
                                let _ = queue.queue(move |model| model.apply_sample(Err(msg)));
                                None
                            }
                        }
                    };
                }
                if let Some(ref plat) = platform {
                    let outcome = sample_once(plat, &mut cached_paths, refresh_storage);
                    let _ = queue.queue(move |model| model.apply_sample(outcome));
                }
                let deadline = Instant::now() + Duration::from_millis(EVERY_MS as u64);
                let mut guard = state.wake.lock().unwrap_or_else(PoisonError::into_inner);
                while !guard.stop && !guard.trigger && guard.active {
                    let now = Instant::now();
                    if now >= deadline {
                        break;
                    }
                    let (g, res) = state.cv.wait_timeout(guard, deadline - now).unwrap_or_else(PoisonError::into_inner);
                    guard = g;
                    if res.timed_out() {
                        break;
                    }
                }
                if guard.stop {
                    break;
                }
            }
            alive.store(false, Ordering::Relaxed);
        });
        self.as_mut().rust_mut().worker = Some(handle);
    }

    fn wake_worker(&self, trigger: bool, refresh_storage: bool) {
        let mut guard = self.worker_state.wake.lock().unwrap_or_else(PoisonError::into_inner);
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

    fn set_platform_library(mut self: Pin<&mut Self>, path: QString) {
        if self.platform_library != path {
            self.as_mut().rust_mut().platform_library = path;
            self.as_mut().platform_library_changed();
            let trigger = self.active;
            self.as_mut().wake_worker(trigger, false);
            if self.active {
                self.as_mut().ensure_worker();
            }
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
                let cpu = snap.cpu();
                let mem = snap.host_memory();
                let gpu = snap.host_gpu();
                let proc_obj = snap.process();
                let pmem = snap.process_memory();
                let pgpu = snap.process_gpu();
                let st = snap.storage();
                {
                    let mut r = self.as_mut().rust_mut();
                    r.ready = true;
                    r.cpu_model = QString::from(cpu["model"].as_str().unwrap_or(""));
                    r.physical_cores = cpu["physical_cores"].as_i64().unwrap_or(0) as i32;
                    r.logical_cores = cpu["logical_cores"].as_i64().unwrap_or(0) as i32;
                    r.cpu_avg_mhz = cpu["avg_mhz"].as_f64().unwrap_or(-1.0);
                    r.cpu_max_mhz = cpu["max_mhz"].as_f64().unwrap_or(-1.0);
                    r.cpu_total_pct = cpu["total_pct"].as_f64().unwrap_or(-1.0);
                    r.cpu_iowait_pct = cpu["iowait_pct"].as_f64().unwrap_or(-1.0);
                    r.ram_used_bytes = mem.and_then(|m| m["used_bytes"].as_i64()).unwrap_or(0);
                    r.ram_total_bytes = mem.and_then(|m| m["total_bytes"].as_i64()).unwrap_or(0);
                    r.ram_available_bytes = mem.and_then(|m| m["available_bytes"].as_i64()).unwrap_or(0);
                    r.swap_used_bytes = mem.and_then(|m| m["swap_used_bytes"].as_i64()).unwrap_or(0);
                    r.swap_total_bytes = mem.and_then(|m| m["swap_total_bytes"].as_i64()).unwrap_or(0);
                    r.gpu_name = QString::from(gpu.and_then(|g| g["name"].as_str()).unwrap_or(""));
                    r.gpu_driver = QString::from(gpu.and_then(|g| g["driver"].as_str()).unwrap_or(""));
                    r.gpu_busy_pct = gpu.and_then(|g| g["busy_pct"].as_f64()).unwrap_or(-1.0);
                    r.gpu_vram_used_bytes = gpu.and_then(|g| g["vram_used_bytes"].as_i64()).unwrap_or(-1);
                    r.gpu_vram_total_bytes = gpu.and_then(|g| g["vram_total_bytes"].as_i64()).unwrap_or(-1);
                    r.gpu_gtt_used_bytes = gpu.and_then(|g| g["gtt_used_bytes"].as_i64()).unwrap_or(-1);
                    r.gpu_temp_c = gpu.and_then(|g| g["temp_c"].as_f64()).unwrap_or(-1.0);
                    r.proc_pid = snap.pid() as i32;
                    r.proc_cpu_host_pct = proc_obj["cpu_total_host_pct"].as_f64().unwrap_or(-1.0);
                    r.proc_cpu_one_core_pct = proc_obj["cpu_one_core_pct"].as_f64().unwrap_or(-1.0);
                    r.single_core_bound = proc_obj["single_core_bound"].as_bool().unwrap_or(false);
                    r.proc_rss_bytes = pmem.and_then(|m| m["rss_bytes"].as_i64()).unwrap_or(0);
                    r.proc_pss_bytes = pmem.and_then(|m| m["pss_bytes"].as_i64()).unwrap_or(-1);
                    r.proc_private_bytes = pmem.and_then(|m| m["private_bytes"].as_i64()).unwrap_or(-1);
                    r.proc_gpu_available = pgpu["available"].as_bool().unwrap_or(false);
                    r.proc_gpu_gfx_pct = pgpu["gfx_pct"].as_f64().unwrap_or(-1.0);
                    r.proc_gpu_vram_bytes = pgpu["vram_bytes"].as_i64().unwrap_or(-1);
                    r.writable_storage_bytes = st["writable_total_bytes"].as_i64().unwrap_or(0);
                    r.games_library_bytes = snap.games_library_bytes().map_or(-1, |v| v as i64);
                    r.storage_pending = st["pending"].as_bool().unwrap_or(false);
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

    #[test]
    fn telemetry_projection_formats_host_process_and_storage_cleanly() {
        let snap = SysTelemetrySnapshot::from_value(json!({
            "schema": 1,
            "host": {
                "cpu": {
                    "model": "Ryzen 7",
                    "physical_cores": 8,
                    "logical_cores": 16,
                    "avg_mhz": 4200.0,
                    "max_mhz": 5400.0,
                    "total_pct": 18.4,
                    "iowait_pct": 0.5,
                    "per_core": [{ "id": 0, "mhz": 4200.0, "busy_pct": 21.0 }]
                },
                "memory": { "total_bytes": 32u64 * 1024 * 1024 * 1024, "used_bytes": 12u64 * 1024 * 1024 * 1024 },
                "gpu": {
                    "card": "card0", "driver": "amdgpu", "name": "RX 6800",
                    "busy_pct": 14.0, "vram_used_bytes": 512u64 * 1024 * 1024,
                    "vram_total_bytes": 16u64 * 1024 * 1024 * 1024, "temp_c": 46.0
                },
                "mounts": [{ "mountpoint": "/", "fs_type": "btrfs", "roles": ["DataStore"], "total_bytes": 1000, "used_bytes": 400, "free_bytes": 600 }]
            },
            "process": {
                "pid": 1234,
                "cpu_total_host_pct": 6.25,
                "cpu_one_core_pct": 95.0,
                "single_core_bound": true,
                "memory": { "rss_bytes": 256u64 * 1024 * 1024, "pss_bytes": 210u64 * 1024 * 1024, "private_bytes": 190u64 * 1024 * 1024 },
                "gpu": { "available": false },
                "storage": {
                    "categories": { "saves": 2048, "save_states": 4096 },
                    "writable_total_bytes": 6144,
                    "games_library_bytes": 10u64 * 1024 * 1024 * 1024
                }
            }
        }));
        let view = project_telemetry_view(&snap);
        assert_eq!(view["host"]["topology"], "8C / 16T");
        assert_eq!(view["host"]["perCore"][0]["summary"], "C0: 21.0% @ 4.20 GHz");
        assert_eq!(view["host"]["mounts"][0]["mountpoint"], "/");
        assert_eq!(view["process"]["singleCoreBound"], true);
        assert_eq!(view["process"]["gpuGfxText"], "N/A (driver lacks fdinfo)");
        assert_eq!(view["process"]["writableTotalText"], "6 KiB");
        assert_eq!(view["process"]["gamesRefText"], "10.00 GiB");
    }
}
