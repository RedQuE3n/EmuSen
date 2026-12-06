//! Per-process CPU, thread groups, memory, and DRM fdinfo telemetry collection.

use super::types::{
    DrmClientTicks, DrmSample, ProcessGpuUsage, ProcessMemory, ProcessSample, ProcessTelemetry, StorageFootprint,
    ThreadGroupUsage, ThreadInfo,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

fn parse_proc_stat_ticks(text: &str) -> Option<u64> {
    let rparen = text.rfind(')')?;
    let rest: Vec<&str> = text[rparen + 1..].split_whitespace().collect();
    let utime = rest.get(11)?.parse::<u64>().ok()?;
    let stime = rest.get(12)?.parse::<u64>().ok()?;
    Some(utime.saturating_add(stime))
}

pub(super) fn read_process_sample(self_dir: &Path) -> ProcessSample {
    let proc_ticks = std::fs::read_to_string(self_dir.join("stat")).ok().and_then(|s| parse_proc_stat_ticks(&s)).unwrap_or(0);
    let mut threads = HashMap::new();
    if let Ok(entries) = std::fs::read_dir(self_dir.join("task")) {
        for entry in entries.flatten() {
            let Ok(tid) = entry.file_name().to_string_lossy().parse::<u32>() else { continue };
            if let Some(ticks) = std::fs::read_to_string(entry.path().join("stat")).ok().and_then(|s| parse_proc_stat_ticks(&s)) {
                threads.insert(tid, ticks);
            }
        }
    }
    ProcessSample { proc_ticks, threads }
}

fn classify_thread_group(comm: &str, is_main: bool) -> &'static str {
    let lower = comm.to_ascii_lowercase();
    if ["render", "vulkan", "serenity", "qsg", "rhi", "mesa", "amdgpu", "radeon", "vk", "presenter", "emu-shd-"].iter().any(|k| lower.contains(k)) {
        "render"
    } else if ["audio", "endymion", "pipewire", "pw-", "pulse", "alsa", "snd", "emu-ui-bell"].iter().any(|k| lower.contains(k)) {
        "audio"
    } else if [
        "scrape", "hash", "save", "library", "download", "rewind", "tool", "chd", "galaxia", "telemetry", "identify",
        "emu-lib-", "emu-page-", "emu-theme-", "emu-cfg-", "emu-tool-", "emu-scrape", "emu-chd-", "emu-sysinfo", "emu-sess-job", "emusen-diag", "dianash-pipe",
    ]
    .iter()
    .any(|k| lower.contains(k))
    {
        "jobs"
    } else if ["core", "emulate", "marsrt", "sapphire", "diamond", "venus", "moon", "mercury", "nephrite", "endou", "compiler", "crystal", "emu-frame"].iter().any(|k| lower.contains(k)) {
        "core"
    } else if is_main || ["ui", "qml", "qt", "wayland", "pads", "emu-app-"].iter().any(|k| lower.contains(k)) {
        "ui"
    } else {
        "other"
    }
}

pub(super) fn parse_smaps_rollup(text: &str) -> Option<ProcessMemory> {
    let mut rss = None;
    let mut pss = None;
    let mut priv_clean = 0u64;
    let mut priv_dirty = 0u64;
    let mut has_priv = false;
    let mut swap = None;
    for line in text.lines() {
        let Some((key, rest)) = line.split_once(':') else { continue };
        let Some(kb) = rest.split_whitespace().next().and_then(|n| n.parse::<u64>().ok()) else { continue };
        let bytes = kb.saturating_mul(1024);
        match key.trim() {
            "Rss" => rss = Some(bytes),
            "Pss" => pss = Some(bytes),
            "Private_Clean" => {
                priv_clean = bytes;
                has_priv = true;
            }
            "Private_Dirty" => {
                priv_dirty = bytes;
                has_priv = true;
            }
            "Swap" => swap = Some(bytes),
            _ => {}
        }
    }
    rss.map(|rss_bytes| ProcessMemory { rss_bytes, pss_bytes: pss, private_bytes: has_priv.then_some(priv_clean.saturating_add(priv_dirty)), swap_bytes: swap })
}

pub(super) fn parse_proc_status_mem(text: &str) -> Option<ProcessMemory> {
    let mut rss = None;
    let mut swap = None;
    for line in text.lines() {
        let Some((key, rest)) = line.split_once(':') else { continue };
        let Some(kb) = rest.split_whitespace().next().and_then(|n| n.parse::<u64>().ok()) else { continue };
        match key.trim() {
            "VmRSS" => rss = Some(kb.saturating_mul(1024)),
            "VmSwap" => swap = Some(kb.saturating_mul(1024)),
            _ => {}
        }
    }
    rss.map(|rss_bytes| ProcessMemory { rss_bytes, pss_bytes: None, private_bytes: None, swap_bytes: swap })
}

fn parse_size_unit(val: &str) -> Option<u64> {
    let mut parts = val.split_whitespace();
    let num = parts.next()?.parse::<u64>().ok()?;
    let mult = match parts.next() {
        None | Some("B") => 1,
        Some("KiB") => 1024,
        Some("MiB") => 1024 * 1024,
        Some("GiB") => 1024 * 1024 * 1024,
        Some("KB") => 1000,
        Some("MB") => 1_000_000,
        Some("GB") => 1_000_000_000,
        Some(_) => return None,
    };
    Some(num.saturating_mul(mult))
}

fn parse_ns_unit(val: &str) -> Option<u64> {
    let mut parts = val.split_whitespace();
    let num = parts.next()?.parse::<u64>().ok()?;
    match parts.next() {
        None | Some("ns") => Some(num),
        _ => None,
    }
}

pub(super) struct ParsedFdinfo {
    pub(super) client_key: String,
    pub(super) vram_bytes: Option<u64>,
    pub(super) gtt_bytes: Option<u64>,
    pub(super) ticks: DrmClientTicks,
}

pub(super) fn parse_drm_fdinfo(text: &str, fallback_key: &str) -> Option<ParsedFdinfo> {
    let mut driver = None::<String>;
    let mut client_id = None::<String>;
    let mut pdev = None::<String>;
    let mut vram_bytes = None;
    let mut gtt_bytes = None;
    let mut ticks = DrmClientTicks::default();
    let mut is_drm = false;

    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else { continue };
        let (key, val) = (k.trim(), v.trim());
        match key {
            "drm-driver" => {
                is_drm = true;
                driver = Some(val.to_string());
            }
            "drm-client-id" => {
                is_drm = true;
                client_id = Some(val.to_string());
            }
            "drm-pdev" => {
                is_drm = true;
                pdev = Some(val.to_string());
            }
            "drm-memory-vram" => vram_bytes = parse_size_unit(val),
            "drm-memory-gtt" => gtt_bytes = parse_size_unit(val),
            "drm-engine-gfx" | "drm-engine-render" => ticks.gfx_ns = parse_ns_unit(val),
            "drm-engine-compute" => ticks.compute_ns = parse_ns_unit(val),
            "drm-engine-copy" => ticks.copy_ns = parse_ns_unit(val),
            _ => {}
        }
    }
    if !is_drm {
        return None;
    }
    let client_key = match (driver.as_deref(), client_id.as_deref()) {
        (Some(d), Some(id)) => format!("{d}:{id}"),
        (None, Some(id)) => format!("drm:{id}"),
        _ => format!("{}:{}:{fallback_key}", driver.as_deref().unwrap_or("drm"), pdev.as_deref().unwrap_or("")),
    };
    Some(ParsedFdinfo { client_key, vram_bytes, gtt_bytes, ticks })
}

pub(super) struct DrmRawSnapshot {
    pub(super) sample: DrmSample,
    vram_bytes: Option<u64>,
    gtt_bytes: Option<u64>,
    clients: u32,
}

pub(super) fn read_drm_fdinfo_raw(self_dir: &Path) -> DrmRawSnapshot {
    let Ok(entries) = std::fs::read_dir(self_dir.join("fd")) else {
        return DrmRawSnapshot { sample: DrmSample::default(), vram_bytes: None, gtt_bytes: None, clients: 0 };
    };
    let mut seen = BTreeSet::new();
    let mut sample = DrmSample::default();
    let mut vram_sum = None::<u64>;
    let mut gtt_sum = None::<u64>;
    for entry in entries.flatten() {
        let fd_name = entry.file_name().to_string_lossy().into_owned();
        let Ok(target) = std::fs::read_link(entry.path()) else { continue };
        let target_str = target.to_string_lossy();
        if !target_str.starts_with("/dev/dri/renderD") && !target_str.starts_with("/dev/dri/card") {
            continue;
        }
        let Ok(info_text) = std::fs::read_to_string(self_dir.join("fdinfo").join(&fd_name)) else { continue };
        let Some(parsed) = parse_drm_fdinfo(&info_text, &fd_name) else { continue };
        if !seen.insert(parsed.client_key.clone()) {
            continue;
        }
        if let Some(v) = parsed.vram_bytes {
            vram_sum = Some(vram_sum.unwrap_or(0).saturating_add(v));
        }
        if let Some(g) = parsed.gtt_bytes {
            gtt_sum = Some(gtt_sum.unwrap_or(0).saturating_add(g));
        }
        sample.clients.insert(parsed.client_key, parsed.ticks);
    }
    DrmRawSnapshot { clients: seen.len() as u32, sample, vram_bytes: vram_sum, gtt_bytes: gtt_sum }
}

pub(super) fn engine_pct(prev: Option<&DrmSample>, curr: &DrmSample, wall_ns: u64, pick: impl Fn(&DrmClientTicks) -> Option<u64>) -> Option<f64> {
    let prev = prev?;
    if wall_ns == 0 {
        return None;
    }
    let mut delta_ns = 0u64;
    let mut any = false;
    for (k, c_ticks) in &curr.clients {
        if let (Some(p_val), Some(c_val)) = (prev.clients.get(k).and_then(&pick), pick(c_ticks)) {
            delta_ns = delta_ns.saturating_add(c_val.saturating_sub(p_val));
            any = true;
        }
    }
    any.then(|| ((delta_ns as f64 / wall_ns as f64) * 100.0).clamp(0.0, 100.0))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_process_telemetry(
    proc_root: &Path,
    logical_cores: u32,
    host_delta: Option<u64>,
    wall_ns: u64,
    prev_proc: Option<&ProcessSample>,
    curr_proc: &ProcessSample,
    prev_drm: Option<&DrmSample>,
    drm_raw: &DrmRawSnapshot,
    storage: StorageFootprint,
) -> ProcessTelemetry {
    let self_dir = proc_root.join("self");
    let pid = std::fs::read_to_string(self_dir.join("stat"))
        .ok()
        .and_then(|s| s.split_whitespace().next()?.parse::<u32>().ok())
        .unwrap_or_else(std::process::id);

    let cores_f = f64::from(logical_cores.max(1));
    let cpu_pcts = |prev_ticks: Option<u64>, curr_ticks: u64, max_core_pct: f64| -> (Option<f64>, Option<f64>) {
        match (prev_ticks, host_delta) {
            (Some(p), Some(hd)) if hd > 0 => {
                let d = curr_ticks.saturating_sub(p);
                let host = ((d as f64 / hd as f64) * 100.0).clamp(0.0, 100.0);
                let core_eq = (host * cores_f).clamp(0.0, max_core_pct);
                (Some(host), Some(core_eq))
            }
            _ => (None, None),
        }
    };

    let (cpu_total_host_pct, cpu_one_core_pct) = cpu_pcts(prev_proc.map(|p| p.proc_ticks), curr_proc.proc_ticks, 100.0 * cores_f);

    let mut groups: BTreeMap<String, ThreadGroupUsage> = ["core", "audio", "render", "ui", "jobs", "other"]
        .into_iter()
        .map(|g| (g.to_string(), ThreadGroupUsage::default()))
        .collect();
    let mut threads = Vec::new();
    let mut sorted_tids: Vec<(u32, u64)> = curr_proc.threads.iter().map(|(&t, &ticks)| (t, ticks)).collect();
    sorted_tids.sort_by_key(|(t, _)| *t);

    for (tid, ticks) in sorted_tids {
        let comm = std::fs::read_to_string(self_dir.join(format!("task/{tid}/comm"))).map(|s| s.trim().to_string()).unwrap_or_default();
        let group = classify_thread_group(&comm, tid == pid);
        let (t_host, t_core) = cpu_pcts(prev_proc.and_then(|p| p.threads.get(&tid).copied()), ticks, 100.0);
        if let Some(entry) = groups.get_mut(group) {
            entry.count += 1;
            if let Some(v) = t_host {
                entry.cpu_total_host_pct = Some(entry.cpu_total_host_pct.unwrap_or(0.0) + v);
            }
            if let Some(v) = t_core {
                entry.cpu_one_core_pct = Some(entry.cpu_one_core_pct.unwrap_or(0.0) + v);
            }
        }
        threads.push(ThreadInfo { tid, comm, group: group.to_string(), cpu_one_core_pct: t_core, cpu_total_host_pct: t_host });
    }

    let peak_thread_one_core_pct = threads.iter().filter_map(|t| t.cpu_one_core_pct).reduce(f64::max);
    let saturated = peak_thread_one_core_pct.unwrap_or(0.0) >= 85.0 || (threads.is_empty() && cpu_one_core_pct.unwrap_or(0.0) >= 85.0);
    let single_core_bound = saturated && cpu_total_host_pct.unwrap_or(0.0) < 50.0;

    let memory = std::fs::read_to_string(self_dir.join("smaps_rollup"))
        .ok()
        .and_then(|s| parse_smaps_rollup(&s))
        .or_else(|| std::fs::read_to_string(self_dir.join("status")).ok().and_then(|s| parse_proc_status_mem(&s)));

    let gpu = ProcessGpuUsage {
        available: drm_raw.clients > 0,
        gfx_pct: engine_pct(prev_drm, &drm_raw.sample, wall_ns, |t| t.gfx_ns),
        compute_pct: engine_pct(prev_drm, &drm_raw.sample, wall_ns, |t| t.compute_ns),
        copy_pct: engine_pct(prev_drm, &drm_raw.sample, wall_ns, |t| t.copy_ns),
        vram_bytes: drm_raw.vram_bytes,
        gtt_bytes: drm_raw.gtt_bytes,
        clients: drm_raw.clients,
    };

    ProcessTelemetry { pid, cpu_total_host_pct, cpu_one_core_pct, peak_thread_one_core_pct, single_core_bound, threads, thread_groups: groups, memory, gpu, storage }
}
