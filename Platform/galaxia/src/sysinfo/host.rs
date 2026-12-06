//! Host CPU, memory, DRM GPU, and mountpoint telemetry readers from procfs and sysfs.

use super::types::{CpuCoreInfo, CpuTickRow, HostCpu, HostGpu, HostMemory, HostMount, ProcStatSample, ResolvedStoragePaths};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct CpuInfoParsed {
    pub(super) model: Option<String>,
    pub(super) physical_cores: u32,
    pub(super) logical_cores: u32,
    pub(super) mhz: Vec<Option<f64>>,
}

pub(super) fn parse_cpuinfo(text: &str) -> CpuInfoParsed {
    let mut model = None;
    let mut logical = 0u32;
    let mut core_pairs = BTreeSet::new();
    let mut cpu_cores_hint = None;
    let mut mhz = Vec::new();
    let mut cur_phys = None::<String>;
    let mut cur_core = None::<String>;
    let mut cur_mhz = None::<f64>;
    let mut in_block = false;

    let flush = |in_block: &mut bool, phys: &mut Option<String>, core: &mut Option<String>, m: &mut Option<f64>, pairs: &mut BTreeSet<(String, String)>, mhz_vec: &mut Vec<Option<f64>>| {
        if !*in_block {
            return;
        }
        if let (Some(p), Some(c)) = (phys.take(), core.take()) {
            pairs.insert((p, c));
        } else {
            *phys = None;
            *core = None;
        }
        mhz_vec.push(m.take());
        *in_block = false;
    };

    for line in text.lines() {
        if line.trim().is_empty() {
            flush(&mut in_block, &mut cur_phys, &mut cur_core, &mut cur_mhz, &mut core_pairs, &mut mhz);
            continue;
        }
        let Some((k, v)) = line.split_once(':') else { continue };
        let (key, val) = (k.trim(), v.trim());
        match key {
            "processor" => {
                flush(&mut in_block, &mut cur_phys, &mut cur_core, &mut cur_mhz, &mut core_pairs, &mut mhz);
                in_block = true;
                logical += 1;
            }
            "model name" | "Hardware" | "Processor" if model.is_none() => model = Some(val.to_string()),
            "physical id" => cur_phys = Some(val.to_string()),
            "core id" => cur_core = Some(val.to_string()),
            "cpu cores" if cpu_cores_hint.is_none() => cpu_cores_hint = val.parse::<u32>().ok(),
            "cpu MHz" => cur_mhz = val.parse::<f64>().ok(),
            _ => {}
        }
    }
    flush(&mut in_block, &mut cur_phys, &mut cur_core, &mut cur_mhz, &mut core_pairs, &mut mhz);

    let physical = if !core_pairs.is_empty() {
        core_pairs.len() as u32
    } else {
        cpu_cores_hint.unwrap_or(logical)
    };
    CpuInfoParsed { model, physical_cores: physical, logical_cores: logical, mhz }
}

pub(super) fn parse_proc_stat_text(text: &str) -> Option<ProcStatSample> {
    let mut aggregate = None;
    let mut cores = Vec::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(label) = parts.next() else { continue };
        if !label.starts_with("cpu") {
            continue;
        }
        let nums: Vec<u64> = parts.filter_map(|p| p.parse::<u64>().ok()).collect();
        if nums.len() < 4 {
            continue;
        }
        let total: u64 = nums.iter().take(8).copied().fold(0u64, u64::saturating_add);
        let idle = nums[3];
        let iowait = nums.get(4).copied().unwrap_or(0);
        let row = CpuTickRow { total, busy: total.saturating_sub(idle.saturating_add(iowait)), iowait };
        if label == "cpu" {
            aggregate = Some(row);
        } else if let Ok(id) = label[3..].parse::<u32>() {
            cores.push((id, row));
        }
    }
    aggregate.map(|agg| ProcStatSample { aggregate: agg, cores })
}

pub(super) fn read_proc_stat(path: &Path) -> Option<ProcStatSample> {
    std::fs::read_to_string(path).ok().and_then(|s| parse_proc_stat_text(&s))
}

pub(super) fn cpu_pct_delta(prev: &CpuTickRow, curr: &CpuTickRow) -> Option<(f64, f64)> {
    let total = curr.total.saturating_sub(prev.total);
    if total == 0 {
        return None;
    }
    let busy = curr.busy.saturating_sub(prev.busy);
    let iowait = curr.iowait.saturating_sub(prev.iowait);
    Some((((busy as f64 / total as f64) * 100.0).clamp(0.0, 100.0), ((iowait as f64 / total as f64) * 100.0).clamp(0.0, 100.0)))
}

fn read_u64_file(path: &Path) -> Option<u64> {
    std::fs::read_to_string(path).ok()?.trim().parse::<u64>().ok()
}

pub(super) fn build_host_cpu(proc_root: &Path, sys_root: &Path, prev: Option<&ProcStatSample>, curr: Option<&ProcStatSample>) -> HostCpu {
    let info = std::fs::read_to_string(proc_root.join("cpuinfo")).ok().map(|s| parse_cpuinfo(&s)).unwrap_or_default();
    let logical = info.logical_cores.max(curr.map_or(0, |s| s.cores.len() as u32));
    let physical = info.physical_cores.max(if logical > 0 { 1 } else { 0 }).min(logical.max(1));
    let (total_pct, iowait_pct) = match (prev, curr) {
        (Some(p), Some(c)) => cpu_pct_delta(&p.aggregate, &c.aggregate).map_or((None, None), |(b, io)| (Some(b), Some(io))),
        _ => (None, None),
    };

    let prev_map: HashMap<u32, &CpuTickRow> = prev.map(|p| p.cores.iter().map(|(id, r)| (*id, r)).collect()).unwrap_or_default();
    let curr_map: HashMap<u32, &CpuTickRow> = curr.map(|c| c.cores.iter().map(|(id, r)| (*id, r)).collect()).unwrap_or_default();

    let mut per_core = Vec::with_capacity(logical as usize);
    let mut sum_mhz = 0.0f64;
    let mut count_mhz = 0u32;
    let mut max_mhz = None::<f64>;
    for id in 0..logical {
        let cpufreq = sys_root.join(format!("devices/system/cpu/cpu{id}/cpufreq"));
        let cur = read_u64_file(&cpufreq.join("scaling_cur_freq"))
            .map(|khz| khz as f64 / 1000.0)
            .or_else(|| info.mhz.get(id as usize).copied().flatten());
        let core_max = read_u64_file(&cpufreq.join("cpuinfo_max_freq")).map(|khz| khz as f64 / 1000.0);
        if let Some(m) = cur {
            sum_mhz += m;
            count_mhz += 1;
        }
        if let Some(m) = core_max.or(cur) {
            max_mhz = Some(max_mhz.map_or(m, |prev| prev.max(m)));
        }
        let (busy_pct, core_iowait) = match (prev_map.get(&id), curr_map.get(&id)) {
            (Some(p), Some(c)) => cpu_pct_delta(p, c).map_or((None, None), |(b, io)| (Some(b), Some(io))),
            _ => (None, None),
        };
        per_core.push(CpuCoreInfo { id, mhz: cur, max_mhz: core_max, busy_pct, iowait_pct: core_iowait });
    }

    HostCpu {
        model: info.model,
        physical_cores: physical,
        logical_cores: logical,
        avg_mhz: (count_mhz > 0).then(|| sum_mhz / f64::from(count_mhz)),
        max_mhz,
        total_pct,
        iowait_pct,
        per_core,
    }
}

pub(super) fn parse_meminfo(text: &str) -> Option<HostMemory> {
    let mut map = HashMap::<&str, u64>::new();
    for line in text.lines() {
        let Some((key, rest)) = line.split_once(':') else { continue };
        let Some(num) = rest.split_whitespace().next().and_then(|n| n.parse::<u64>().ok()) else { continue };
        map.insert(key.trim(), num.saturating_mul(1024));
    }
    let total_bytes = *map.get("MemTotal")?;
    let free_bytes = map.get("MemFree").copied().unwrap_or(0);
    let buffers_bytes = map.get("Buffers").copied().unwrap_or(0);
    let cached_bytes = map.get("Cached").copied().unwrap_or(0);
    let available_bytes = map.get("MemAvailable").copied().unwrap_or_else(|| free_bytes.saturating_add(buffers_bytes).saturating_add(cached_bytes));
    let used_bytes = total_bytes.saturating_sub(available_bytes);
    let swap_total_bytes = map.get("SwapTotal").copied().unwrap_or(0);
    let swap_free_bytes = map.get("SwapFree").copied().unwrap_or(0);
    let swap_used_bytes = swap_total_bytes.saturating_sub(swap_free_bytes);
    Some(HostMemory { total_bytes, available_bytes, used_bytes, free_bytes, buffers_bytes, cached_bytes, swap_total_bytes, swap_used_bytes, swap_free_bytes })
}

fn read_trimmed(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

fn read_hwmon_metrics(device_dir: &Path) -> (Option<f64>, Option<f64>) {
    let hwmon_dir = device_dir.join("hwmon");
    let Ok(entries) = std::fs::read_dir(&hwmon_dir) else { return (None, None) };
    let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dirs.sort();
    for dir in dirs {
        let temp = read_u64_file(&dir.join("temp1_input")).map(|mdeg| mdeg as f64 / 1000.0);
        let freq = read_u64_file(&dir.join("freq1_input")).map(|hz| hz as f64 / 1_000_000.0);
        if temp.is_some() || freq.is_some() {
            return (temp, freq);
        }
    }
    (None, None)
}

fn parse_active_sclk_mhz(device_dir: &Path) -> Option<f64> {
    let text = std::fs::read_to_string(device_dir.join("pp_dpm_sclk")).ok()?;
    for line in text.lines() {
        if !line.contains('*') {
            continue;
        }
        for tok in line.split_whitespace() {
            if let Some(num) = tok.strip_suffix("Mhz").or_else(|| tok.strip_suffix("MHz")) {
                if let Ok(mhz) = num.parse::<f64>() {
                    return Some(mhz);
                }
            }
        }
    }
    None
}

pub(super) fn read_drm_gpus(drm_root: &Path, preferred_pci_slot: Option<&str>, preferred_vendor: Option<&str>, preferred_device: Option<&str>) -> (Option<HostGpu>, Vec<HostGpu>) {
    let Ok(entries) = std::fs::read_dir(drm_root) else { return (None, Vec::new()) };
    let mut cards: Vec<(u32, String, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let num = name.strip_prefix("card").filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))?.parse::<u32>().ok()?;
            Some((num, name, e.path()))
        })
        .collect();
    cards.sort_by_key(|(num, _, _)| *num);

    let mut gpus = Vec::new();
    for (_, card, card_path) in cards {
        let dev = card_path.join("device");
        if !dev.exists() {
            continue;
        }
        let uevent = std::fs::read_to_string(dev.join("uevent")).unwrap_or_default();
        let mut driver = None;
        let mut pci_slot = None;
        for line in uevent.lines() {
            if let Some(v) = line.strip_prefix("DRIVER=") {
                driver = Some(v.trim().to_string());
            } else if let Some(v) = line.strip_prefix("PCI_SLOT_NAME=") {
                pci_slot = Some(v.trim().to_string());
            }
        }
        let vendor = read_trimmed(&dev.join("vendor"));
        let device = read_trimmed(&dev.join("device"));
        let name = read_trimmed(&dev.join("product_name")).or_else(|| read_trimmed(&dev.join("marketing_name")));
        let boot_vga = read_trimmed(&dev.join("boot_vga")).as_deref() == Some("1");
        let busy_pct = read_u64_file(&dev.join("gpu_busy_percent")).map(|v| v as f64);
        let mem_busy_pct = read_u64_file(&dev.join("mem_busy_percent")).map(|v| v as f64);
        let vram_used_bytes = read_u64_file(&dev.join("mem_info_vram_used"));
        let vram_total_bytes = read_u64_file(&dev.join("mem_info_vram_total"));
        let gtt_used_bytes = read_u64_file(&dev.join("mem_info_gtt_used"));
        let (temp_c, hwmon_mhz) = read_hwmon_metrics(&dev);
        let sclk_mhz = parse_active_sclk_mhz(&dev).or(hwmon_mhz);
        gpus.push(HostGpu { card, driver, vendor, device, pci_slot, name, boot_vga, busy_pct, mem_busy_pct, vram_used_bytes, vram_total_bytes, gtt_used_bytes, temp_c, sclk_mhz });
    }

    let primary = pick_primary_gpu(&gpus, preferred_pci_slot, preferred_vendor, preferred_device).cloned();
    (primary, gpus)
}

fn pick_primary_gpu<'a>(gpus: &'a [HostGpu], preferred_pci_slot: Option<&str>, preferred_vendor: Option<&str>, preferred_device: Option<&str>) -> Option<&'a HostGpu> {
    if let Some(slot) = preferred_pci_slot.filter(|s| !s.is_empty()) {
        if let Some(found) = gpus.iter().find(|g| g.pci_slot.as_deref().is_some_and(|s| s.eq_ignore_ascii_case(slot))) {
            return Some(found);
        }
    }
    if let (Some(v), Some(d)) = (preferred_vendor.filter(|s| !s.is_empty()), preferred_device.filter(|s| !s.is_empty())) {
        if let Some(found) = gpus.iter().find(|g| g.vendor.as_deref().is_some_and(|x| x.eq_ignore_ascii_case(v)) && g.device.as_deref().is_some_and(|x| x.eq_ignore_ascii_case(d))) {
            return Some(found);
        }
    }
    gpus.iter().max_by_key(|g| {
        let supported = matches!(g.driver.as_deref(), Some("amdgpu" | "i915" | "xe"));
        let vram_total = g.vram_total_bytes.unwrap_or(0);
        let busy = g.busy_pct.map_or(0u64, |v| (v * 10.0) as u64);
        (supported, g.vram_total_bytes.is_some(), g.boot_vga, vram_total, busy)
    })
}

#[derive(Clone, Debug)]
struct MountEntry {
    mount_id: String,
    mountpoint: String,
    fs_type: String,
}

pub(super) fn unescape_mount_path(raw: &str) -> String {
    let mut out = Vec::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 4 <= bytes.len() && bytes[i + 1..i + 4].iter().all(|b| matches!(b, b'0'..=b'7')) {
            let code = ((bytes[i + 1] - b'0') << 6) | ((bytes[i + 2] - b'0') << 3) | (bytes[i + 3] - b'0');
            out.push(code);
            i += 4;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_mountinfo(text: &str) -> Vec<MountEntry> {
    let mut entries = Vec::new();
    for line in text.lines() {
        let Some((left, right)) = line.split_once(" - ") else { continue };
        let left_fields: Vec<&str> = left.split(' ').collect();
        let right_fields: Vec<&str> = right.split(' ').collect();
        if left_fields.len() < 5 || right_fields.is_empty() {
            continue;
        }
        entries.push(MountEntry {
            mount_id: left_fields[0].to_string(),
            mountpoint: unescape_mount_path(left_fields[4]),
            fs_type: right_fields[0].to_string(),
        });
    }
    entries
}

fn find_mount<'a>(entries: &'a [MountEntry], target: &Path) -> Option<&'a MountEntry> {
    let norm = std::fs::canonicalize(target).unwrap_or_else(|_| target.to_path_buf());
    let target_str = norm.to_string_lossy();
    let mut best: Option<&MountEntry> = None;
    let mut best_len = 0usize;
    for entry in entries {
        let mp = entry.mountpoint.as_str();
        let matches = if mp == "/" {
            target_str.starts_with('/')
        } else {
            target_str.as_ref() == mp || target_str.starts_with(&format!("{mp}/"))
        };
        if matches && mp.len() >= best_len {
            best_len = mp.len();
            best = Some(entry);
        }
    }
    best
}

fn existing_ancestor(path: &Path) -> Option<PathBuf> {
    let mut cur = Some(path);
    while let Some(p) = cur {
        if p.exists() {
            return Some(p.to_path_buf());
        }
        cur = p.parent();
    }
    None
}

#[cfg(target_os = "linux")]
fn statvfs_bytes(path: &Path) -> Option<(u64, u64, u64)> {
    let c_path = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).ok()?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: `c_path` is a NUL-terminated path and `st` is valid writable `statvfs` storage.
    if unsafe { libc::statvfs(c_path.as_ptr(), &mut st) } != 0 {
        return None;
    }
    let frsize = if st.f_frsize > 0 { st.f_frsize as u64 } else { st.f_bsize as u64 };
    let total = (st.f_blocks as u64).saturating_mul(frsize);
    let free = (st.f_bavail as u64).saturating_mul(frsize);
    let used = total.saturating_sub((st.f_bfree as u64).saturating_mul(frsize));
    Some((total, used, free))
}

#[cfg(not(target_os = "linux"))]
fn statvfs_bytes(_path: &Path) -> Option<(u64, u64, u64)> {
    None
}

pub(super) fn read_host_mounts(mountinfo_path: &Path, paths: &ResolvedStoragePaths) -> Vec<HostMount> {
    let Ok(mountinfo_text) = std::fs::read_to_string(mountinfo_path) else { return Vec::new() };
    let mut targets: Vec<(&str, PathBuf)> = vec![("root", PathBuf::from("/"))];
    if let Some(ds) = &paths.data_store {
        if let Some(existing) = existing_ancestor(ds) {
            targets.push(("data_store", existing));
        }
    }
    if let Some(games) = &paths.games {
        if games.exists() {
            targets.push(("games", games.clone()));
        }
    }
    collect_mounts(&mountinfo_text, &targets, &statvfs_bytes)
}

pub(super) fn collect_mounts(mountinfo_text: &str, targets: &[(&str, PathBuf)], stat_fn: &dyn Fn(&Path) -> Option<(u64, u64, u64)>) -> Vec<HostMount> {
    let entries = parse_mountinfo(mountinfo_text);
    let mut out: Vec<HostMount> = Vec::new();
    let mut by_key: HashMap<(String, String), usize> = HashMap::new();
    for (role, path) in targets {
        let Some(entry) = find_mount(&entries, path) else { continue };
        let key = (entry.mount_id.clone(), entry.mountpoint.clone());
        if let Some(&idx) = by_key.get(&key) {
            if !out[idx].roles.iter().any(|r| r == role) {
                out[idx].roles.push((*role).to_string());
            }
            continue;
        }
        let Some((total_bytes, used_bytes, free_bytes)) = stat_fn(Path::new(&entry.mountpoint)).or_else(|| stat_fn(path)) else { continue };
        let idx = out.len();
        by_key.insert(key, idx);
        out.push(HostMount {
            mountpoint: entry.mountpoint.clone(),
            fs_type: entry.fs_type.clone(),
            roles: vec![(*role).to_string()],
            total_bytes,
            used_bytes,
            free_bytes,
        });
    }
    out
}
