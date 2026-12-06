use super::host::{
    collect_mounts, cpu_pct_delta, parse_cpuinfo, parse_meminfo, parse_proc_stat_text, read_drm_gpus,
    unescape_mount_path,
};
use super::process::{engine_pct, parse_drm_fdinfo, parse_proc_status_mem, parse_smaps_rollup};
use super::storage::{compute_storage_footprint, finish_storage_walk, resolve_storage_footprint_in};
use super::types::{DrmClientTicks, DrmSample, ResolvedStoragePaths, SamplerState, StorageCacheState};
use super::*;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use crate::test_support::TempDir;

#[test]
fn parses_cpuinfo_and_two_sample_proc_stat_deltas() {
    let cpuinfo = "\
processor\t: 0
model name\t: AMD Ryzen 7 7700X 8-Core Processor
cpu MHz\t\t: 4500.000
physical id\t: 0
core id\t\t: 0
cpu cores\t: 2

processor\t: 1
model name\t: AMD Ryzen 7 7700X 8-Core Processor
cpu MHz\t\t: 4600.000
physical id\t: 0
core id\t\t: 0
cpu cores\t: 2

processor\t: 2
model name\t: AMD Ryzen 7 7700X 8-Core Processor
cpu MHz\t\t: 4700.000
physical id\t: 0
core id\t\t: 1
cpu cores\t: 2
";
    let parsed = parse_cpuinfo(cpuinfo);
    assert_eq!(parsed.model.as_deref(), Some("AMD Ryzen 7 7700X 8-Core Processor"));
    assert_eq!(parsed.physical_cores, 2);
    assert_eq!(parsed.logical_cores, 3);
    assert_eq!(parsed.mhz, vec![Some(4500.0), Some(4600.0), Some(4700.0)]);

    let s1 = parse_proc_stat_text("cpu  100 0 50 840 10 0 0 0\ncpu0 50 0 25 420 5 0 0 0\ncpu1 50 0 25 420 5 0 0 0\n").unwrap();
    let s2 = parse_proc_stat_text("cpu  200 0 100 1020 30 0 0 0\ncpu0 130 0 45 430 15 0 0 0\ncpu1 70 0 55 590 15 0 0 0\n").unwrap();
    let (busy, iowait) = cpu_pct_delta(&s1.aggregate, &s2.aggregate).unwrap();
    assert!((busy - (150.0 / 350.0) * 100.0).abs() < 0.01);
    assert!((iowait - (20.0 / 350.0) * 100.0).abs() < 0.01);
    let (c0_busy, _) = cpu_pct_delta(&s1.cores[0].1, &s2.cores[0].1).unwrap();
    assert!((c0_busy - (100.0 / 120.0) * 100.0).abs() < 0.01);
}

#[test]
fn parses_meminfo_and_smaps_with_status_fallback() {
    let mem = "MemTotal: 32000000 kB\nMemFree: 1000000 kB\nMemAvailable: 20000000 kB\nBuffers: 50000 kB\nCached: 5000000 kB\nSwapTotal: 8000000 kB\nSwapFree: 6000000 kB\n";
    let hm = parse_meminfo(mem).unwrap();
    assert_eq!(hm.total_bytes, 32_000_000 * 1024);
    assert_eq!(hm.available_bytes, 20_000_000 * 1024);
    assert_eq!(hm.used_bytes, 12_000_000 * 1024);
    assert_eq!(hm.swap_used_bytes, 2_000_000 * 1024);

    let smaps = "Rss: 2000 kB\nPss: 1500 kB\nPrivate_Clean: 200 kB\nPrivate_Dirty: 800 kB\nSwap: 100 kB\n";
    let pm = parse_smaps_rollup(smaps).unwrap();
    assert_eq!(pm.rss_bytes, 2000 * 1024);
    assert_eq!(pm.pss_bytes, Some(1500 * 1024));
    assert_eq!(pm.private_bytes, Some(1000 * 1024));
    assert_eq!(pm.swap_bytes, Some(100 * 1024));

    let fallback = parse_proc_status_mem("Name: emusen\nVmRSS: 4096 kB\nVmSwap: 0 kB\n").unwrap();
    assert_eq!(fallback, ProcessMemory { rss_bytes: 4096 * 1024, pss_bytes: None, private_bytes: None, swap_bytes: Some(0) });
}

#[test]
fn enumerates_multi_gpu_sysfs_honestly_and_handles_missing_nodes() {
    let tmp = TempDir::new("drm-sysfs");
    let drm = tmp.path();
    assert_eq!(read_drm_gpus(drm, None, None, None), (None, Vec::new()));

    let c0 = drm.join("card0/device");
    std::fs::create_dir_all(&c0).unwrap();
    std::fs::write(c0.join("uevent"), "DRIVER=amdgpu\nPCI_SLOT_NAME=0000:0f:00.0\n").unwrap();
    std::fs::write(c0.join("vendor"), "0x1002\n").unwrap();
    std::fs::write(c0.join("device"), "0x164e\n").unwrap();
    std::fs::write(c0.join("boot_vga"), "0\n").unwrap();
    std::fs::write(c0.join("mem_info_vram_total"), "536870912\n").unwrap();
    std::fs::create_dir_all(drm.join("card0-DP-1")).unwrap();

    let c1 = drm.join("card1/device/hwmon/hwmon2");
    std::fs::create_dir_all(&c1).unwrap();
    let c1_dev = drm.join("card1/device");
    std::fs::write(c1_dev.join("uevent"), "DRIVER=amdgpu\nPCI_SLOT_NAME=0000:03:00.0\n").unwrap();
    std::fs::write(c1_dev.join("vendor"), "0x1002\n").unwrap();
    std::fs::write(c1_dev.join("device"), "0x73bf\n").unwrap();
    std::fs::write(c1_dev.join("boot_vga"), "1\n").unwrap();
    std::fs::write(c1_dev.join("gpu_busy_percent"), "24\n").unwrap();
    std::fs::write(c1_dev.join("mem_info_vram_total"), "17163091968\n").unwrap();
    std::fs::write(c1_dev.join("mem_info_vram_used"), "104857600\n").unwrap();
    std::fs::write(c1.join("temp1_input"), "52500\n").unwrap();

    let (primary, all) = read_drm_gpus(drm, None, None, None);
    assert_eq!(all.len(), 2);
    let p = primary.unwrap();
    assert_eq!(p.card, "card1");
    assert_eq!(p.busy_pct, Some(24.0));
    assert_eq!(p.mem_busy_pct, None);
    assert_eq!(p.temp_c, Some(52.5));
    assert_eq!(all[0].busy_pct, None);
    assert_eq!(all[0].temp_c, None);
}

#[test]
fn parses_mountinfo_deduplicates_mounts_and_parses_fdinfo() {
    let mountinfo = "\
46 1 0:38 / / rw,relatime - btrfs /dev/nvme0n1p3 rw
99 46 0:55 / /mnt/nas\\040roms rw - nfs 10.1.1.5:/roms rw
";
    let targets = vec![
        ("root", PathBuf::from("/")),
        ("data_store", PathBuf::from("/home/red")),
        ("games", PathBuf::from("/mnt/nas roms/snes")),
    ];
    let mounts = collect_mounts(mountinfo, &targets, &|p| match p.to_str() {
        Some("/") => Some((1000, 400, 600)),
        Some("/mnt/nas roms") => Some((5000, 2000, 3000)),
        _ => None,
    });
    assert_eq!(mounts.len(), 2);
    assert_eq!(mounts[0].roles, vec!["root", "data_store"]);
    assert_eq!(mounts[1].mountpoint, "/mnt/nas roms");
    assert_eq!(mounts[1].fs_type, "nfs");

    let fd_a = "drm-driver:\tamdgpu\ndrm-client-id:\t42\ndrm-memory-vram:\t1024 KiB\ndrm-memory-gtt:\t512 KiB\ndrm-engine-gfx:\t10000000 ns\n";
    let parsed = parse_drm_fdinfo(fd_a, "3").unwrap();
    assert_eq!(parsed.client_key, "amdgpu:42");
    assert_eq!(parsed.vram_bytes, Some(1024 * 1024));
    assert_eq!(parsed.gtt_bytes, Some(512 * 1024));
    assert_eq!(parsed.ticks.gfx_ns, Some(10_000_000));
}

#[test]
fn storage_breakdown_separates_writable_from_games_without_double_counting_save_states() {
    let tmp = TempDir::new("storage-walk");
    let ds = tmp.join("home");
    let games = tmp.join("roms");
    std::fs::create_dir_all(ds.join("Saves/Save States")).unwrap();
    std::fs::create_dir_all(ds.join("Media")).unwrap();
    std::fs::create_dir_all(ds.join("Shaders")).unwrap();
    std::fs::create_dir_all(&games).unwrap();
    std::fs::write(ds.join("Saves/zelda.srm"), vec![0u8; 100]).unwrap();
    std::fs::write(ds.join("Saves/Save States/zelda.state"), vec![0u8; 250]).unwrap();
    std::fs::write(ds.join("Media/cover.png"), vec![0u8; 400]).unwrap();
    std::fs::write(ds.join("Shaders/crt.slang"), vec![0u8; 50]).unwrap();
    std::fs::write(games.join("zelda.sfc"), vec![0u8; 1024]).unwrap();

    let paths = TelemetryPaths {
        data_store: Some(ds.to_string_lossy().into_owned()),
        games: Some(games.to_string_lossy().into_owned()),
        refresh_storage: true,
        ..TelemetryPaths::default()
    };
    let resolved = ResolvedStoragePaths::from_input(&paths);
    let local_cache = Mutex::new(StorageCacheState::default());
    let fp = resolve_storage_footprint_in(&local_cache, &resolved, true, false, |_, _, _| {});
    assert_eq!(fp.categories.saves, 100);
    assert_eq!(fp.categories.save_states, 250);
    assert_eq!(fp.categories.media, 400);
    assert_eq!(fp.categories.shaders, 50);
    assert_eq!(fp.writable_total_bytes, 800);
    assert_eq!(fp.games_library_bytes, Some(1024));
    assert!(!fp.pending);
}

#[test]
fn sampler_synthesizes_process_and_thread_cpu_groups_from_synthetic_proc_sys() {
    let tmp = TempDir::new("proc-sys-synth");
    let proc_root = tmp.join("proc");
    let sys_root = tmp.join("sys");
    std::fs::create_dir_all(proc_root.join("self/task/100")).unwrap();
    std::fs::create_dir_all(proc_root.join("self/task/101")).unwrap();
    std::fs::create_dir_all(proc_root.join("self/task/102")).unwrap();
    std::fs::create_dir_all(proc_root.join("self/fd")).unwrap();
    std::fs::create_dir_all(sys_root.join("devices/system/cpu/cpu0/cpufreq")).unwrap();
    std::fs::create_dir_all(sys_root.join("devices/system/cpu/cpu1/cpufreq")).unwrap();
    std::fs::write(sys_root.join("devices/system/cpu/cpu0/cpufreq/scaling_cur_freq"), "5000000\n").unwrap();
    std::fs::write(sys_root.join("devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq"), "5500000\n").unwrap();
    std::fs::write(sys_root.join("devices/system/cpu/cpu1/cpufreq/scaling_cur_freq"), "4800000\n").unwrap();
    std::fs::write(sys_root.join("devices/system/cpu/cpu1/cpufreq/cpuinfo_max_freq"), "5500000\n").unwrap();

    std::fs::write(proc_root.join("cpuinfo"), "processor : 0\nmodel name : Test CPU\nphysical id : 0\ncore id : 0\n\nprocessor : 1\nmodel name : Test CPU\nphysical id : 0\ncore id : 1\n").unwrap();
    std::fs::write(proc_root.join("meminfo"), "MemTotal: 1000 kB\nMemAvailable: 400 kB\nSwapTotal: 200 kB\nSwapFree: 150 kB\n").unwrap();
    std::fs::write(proc_root.join("self/smaps_rollup"), "Rss: 500 kB\nPss: 400 kB\nPrivate_Dirty: 300 kB\nSwap: 0 kB\n").unwrap();
    std::fs::write(proc_root.join("self/task/100/comm"), "emusen-qt\n").unwrap();
    std::fs::write(proc_root.join("self/task/101/comm"), "crystal-core\n").unwrap();
    std::fs::write(proc_root.join("self/task/102/comm"), "endymion-audio\n").unwrap();

    let write_sample = |host_b: u64, host_i: u64, t100: u64, t101: u64, t102: u64| {
        std::fs::write(proc_root.join("stat"), format!("cpu  {host_b} 0 0 {host_i} 0 0 0 0\ncpu0 {host_b} 0 0 {host_i} 0 0 0 0\ncpu1 0 0 0 0 0 0 0 0\n")).unwrap();
        let tot = t100 + t101 + t102;
        std::fs::write(proc_root.join("self/stat"), format!("100 (emusen) R 1 1 1 0 -1 0 0 0 0 0 {tot} 0 0 0 20 0 3 0 0 0 0 0")).unwrap();
        std::fs::write(proc_root.join("self/task/100/stat"), format!("100 (emusen-qt) R 1 1 1 0 -1 0 0 0 0 0 {t100} 0 0 0 20 0 3 0 0 0 0 0")).unwrap();
        std::fs::write(proc_root.join("self/task/101/stat"), format!("101 (crystal-core) R 1 1 1 0 -1 0 0 0 0 0 {t101} 0 0 0 20 0 3 0 0 0 0 0")).unwrap();
        std::fs::write(proc_root.join("self/task/102/stat"), format!("102 (endymion-audio) R 1 1 1 0 -1 0 0 0 0 0 {t102} 0 0 0 20 0 3 0 0 0 0 0")).unwrap();
    };

    let ds = tmp.join("home");
    std::fs::create_dir_all(&ds).unwrap();
    let paths = TelemetryPaths { data_store: Some(ds.to_string_lossy().into_owned()), ..TelemetryPaths::default() };
    let mut local = SamplerState::default();
    let local_cache = Mutex::new(StorageCacheState::default());
    write_sample(100, 100, 10, 10, 5);
    let _ = sample_into_state(&mut local, &paths, &proc_root, &sys_root, &local_cache);
    write_sample(200, 200, 12, 100, 7);
    let snap = sample_into_state(&mut local, &paths, &proc_root, &sys_root, &local_cache);

    assert_eq!(snap.host.cpu.logical_cores, 2);
    assert!((snap.host.cpu.avg_mhz.unwrap() - 4900.0).abs() < 0.01);
    assert!((snap.process.cpu_total_host_pct.unwrap() - 47.0).abs() < 0.01);
    assert!((snap.process.cpu_one_core_pct.unwrap() - 94.0).abs() < 0.01);
    assert!((snap.process.peak_thread_one_core_pct.unwrap() - 90.0).abs() < 0.01);
    assert!(snap.process.single_core_bound);
    let core_group = snap.process.thread_groups.get("core").unwrap();
    assert_eq!(core_group.count, 1);
    assert!((core_group.cpu_one_core_pct.unwrap() - 90.0).abs() < 0.01);
    assert_eq!(snap.process.thread_groups.get("audio").unwrap().count, 1);
    assert_eq!(snap.process.thread_groups.get("ui").unwrap().count, 1);
}

#[test]
fn engine_pct_dedups_drm_clients_and_async_storage_populates_cache() {
    let mut prev = DrmSample::default();
    prev.clients.insert("amdgpu:7".into(), DrmClientTicks { gfx_ns: Some(10_000_000), compute_ns: Some(0), copy_ns: None });
    let mut curr = DrmSample::default();
    curr.clients.insert("amdgpu:7".into(), DrmClientTicks { gfx_ns: Some(35_000_000), compute_ns: Some(5_000_000), copy_ns: None });
    let gfx = engine_pct(Some(&prev), &curr, 100_000_000, |t| t.gfx_ns).unwrap();
    let cmp = engine_pct(Some(&prev), &curr, 100_000_000, |t| t.compute_ns).unwrap();
    let cpy = engine_pct(Some(&prev), &curr, 100_000_000, |t| t.copy_ns);
    assert!((gfx - 25.0).abs() < 0.01);
    assert!((cmp - 5.0).abs() < 0.01);
    assert_eq!(cpy, None);

    let tmp = TempDir::new("async-storage");
    let ds = tmp.join("ds");
    std::fs::create_dir_all(ds.join("Logs")).unwrap();
    std::fs::write(ds.join("Logs/a.log"), vec![0u8; 333]).unwrap();
    let paths = ResolvedStoragePaths::from_input(&TelemetryPaths { data_store: Some(ds.to_string_lossy().into_owned()), async_storage: true, ..TelemetryPaths::default() });
    let local_cache = std::sync::Arc::new(Mutex::new(StorageCacheState::default()));
    let spawn_cache = local_cache.clone();
    let first = resolve_storage_footprint_in(&local_cache, &paths, false, true, move |_, walk_gen, p| {
        std::thread::spawn(move || {
            let fp = compute_storage_footprint(&p);
            finish_storage_walk(&spawn_cache, walk_gen, &p, fp);
        });
    });
    assert!(first.pending);
    let mut loaded = None;
    for _ in 0..50 {
        std::thread::sleep(Duration::from_millis(10));
        let next = resolve_storage_footprint_in(&local_cache, &paths, false, true, |_, _, _| {});
        if !next.pending {
            loaded = Some(next);
            break;
        }
    }
    assert_eq!(loaded.expect("async storage walk did not finish in time").categories.logs, 333);
}

#[test]
fn unescape_mount_path_handles_utf8_and_octal_escapes_without_panic() {
    assert_eq!(unescape_mount_path(r"/mnt/nas\040roms"), "/mnt/nas roms");
    assert_eq!(unescape_mount_path(r"/mnt/caf\303\251"), "/mnt/café");
    assert_eq!(unescape_mount_path("/mnt/\\é"), "/mnt/\\é");
    assert_eq!(unescape_mount_path(r"/mnt/\999\"), r"/mnt/\999\");
}

#[test]
fn storage_walk_gen_prevents_stale_clobber_and_samples_drm_once() {
    let tmp = TempDir::new("gen-and-drm");
    let ds1 = tmp.join("ds1");
    let ds2 = tmp.join("ds2");
    std::fs::create_dir_all(ds1.join("Saves")).unwrap();
    std::fs::create_dir_all(ds2.join("Saves")).unwrap();
    std::fs::write(ds1.join("Saves/a"), vec![0u8; 10]).unwrap();
    std::fs::write(ds2.join("Saves/b"), vec![0u8; 20]).unwrap();
    let p1 = ResolvedStoragePaths::from_input(&TelemetryPaths { data_store: Some(ds1.to_string_lossy().into_owned()), ..TelemetryPaths::default() });
    let p2 = ResolvedStoragePaths::from_input(&TelemetryPaths { data_store: Some(ds2.to_string_lossy().into_owned()), ..TelemetryPaths::default() });

    let cache = Mutex::new(StorageCacheState::default());
    let mut stale_gen = 0;
    let _ = resolve_storage_footprint_in(&cache, &p1, false, true, |_, g, _| stale_gen = g);
    let mut new_gen = 0;
    let _ = resolve_storage_footprint_in(&cache, &p2, false, true, |_, g, _| new_gen = g);
    assert_ne!(stale_gen, new_gen);
    finish_storage_walk(&cache, stale_gen, &p1, compute_storage_footprint(&p1));
    assert_eq!(cache.lock().unwrap().active_gen, Some(new_gen));
    finish_storage_walk(&cache, new_gen, &p2, compute_storage_footprint(&p2));
    assert_eq!(cache.lock().unwrap().active_gen, None);
    assert_eq!(cache.lock().unwrap().footprint.as_ref().unwrap().categories.saves, 20);

    let proc_root = tmp.join("proc");
    let sys_root = tmp.join("sys");
    let fd_dir = proc_root.join("self/fd");
    let fdinfo_dir = proc_root.join("self/fdinfo");
    std::fs::create_dir_all(&fd_dir).unwrap();
    std::fs::create_dir_all(&fdinfo_dir).unwrap();
    std::fs::create_dir_all(proc_root.join("self/task")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink("/dev/dri/renderD128", fd_dir.join("3")).unwrap();
    std::fs::write(fdinfo_dir.join("3"), "drm-driver: amdgpu\ndrm-client-id: 9\ndrm-engine-gfx: 1000 ns\n").unwrap();
    let mut sampler = SamplerState::default();
    let paths = TelemetryPaths { data_store: Some(ds2.to_string_lossy().into_owned()), ..TelemetryPaths::default() };
    let storage = StorageFootprint::default();
    let _ = sample_into_state_with_storage(&mut sampler, &paths, &p2, &proc_root, &sys_root, storage.clone());
    std::thread::sleep(Duration::from_millis(20));
    std::fs::write(fdinfo_dir.join("3"), "drm-driver: amdgpu\ndrm-client-id: 9\ndrm-engine-gfx: 5000000 ns\n").unwrap();
    let snap = sample_into_state_with_storage(&mut sampler, &paths, &p2, &proc_root, &sys_root, storage);
    assert_eq!(snap.process.gpu.clients, 1);
    assert!(snap.process.gpu.gfx_pct.unwrap() <= 100.0);
    assert_eq!(sampler.drm.as_ref().unwrap().clients.get("amdgpu:9").unwrap().gfx_ns, Some(5_000_000));
}
