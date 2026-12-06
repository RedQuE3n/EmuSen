//! Galaxia directory footprint walker and cached asynchronous refresh state.

use super::storage_lock;
use super::types::{ResolvedStoragePaths, StorageCacheState, StorageCategories, StorageFootprint};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use walkdir::WalkDir;

const STORAGE_CACHE_TTL: Duration = Duration::from_secs(60);

fn dir_bytes(root: Option<&Path>, skip: Option<&Path>) -> u64 {
    let Some(root) = root else { return 0 };
    if !root.exists() {
        return 0;
    }
    let skip_canonical = skip.and_then(|s| std::fs::canonicalize(s).ok());
    let mut total = 0u64;
    let walker = WalkDir::new(root).follow_links(false).into_iter().filter_entry(|entry| {
        if let (Some(skip_raw), Some(skip_canon)) = (skip, skip_canonical.as_ref()) {
            if entry.path() == skip_raw {
                return false;
            }
            if entry.file_type().is_dir() && std::fs::canonicalize(entry.path()).ok().as_ref() == Some(skip_canon) {
                return false;
            }
        }
        true
    });
    for entry in walker.flatten() {
        if entry.file_type().is_file() {
            if let Ok(meta) = entry.metadata() {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}

pub(super) fn compute_storage_footprint(paths: &ResolvedStoragePaths) -> StorageFootprint {
    let saves = dir_bytes(paths.saves.as_deref(), paths.save_states.as_deref());
    let save_states = dir_bytes(paths.save_states.as_deref(), None);
    let packages = dir_bytes(paths.packages.as_deref(), None);
    let media = dir_bytes(paths.media.as_deref(), None);
    let artwork = dir_bytes(paths.artwork.as_deref(), None);
    let screenshots = dir_bytes(paths.screenshots.as_deref(), None);
    let shaders = dir_bytes(paths.shaders.as_deref(), None);
    let themes = dir_bytes(paths.themes.as_deref(), None);
    let cores = dir_bytes(paths.cores.as_deref(), None);
    let firmware = dir_bytes(paths.firmware.as_deref(), None);
    let logs = dir_bytes(paths.logs.as_deref(), None);
    let unpacked = dir_bytes(paths.unpacked.as_deref(), None);
    let compressed = dir_bytes(paths.compressed.as_deref(), None);
    let writable_total_bytes = saves
        .saturating_add(save_states)
        .saturating_add(packages)
        .saturating_add(media)
        .saturating_add(artwork)
        .saturating_add(screenshots)
        .saturating_add(shaders)
        .saturating_add(themes)
        .saturating_add(cores)
        .saturating_add(firmware)
        .saturating_add(logs)
        .saturating_add(unpacked)
        .saturating_add(compressed);
    let games_library_bytes = paths.games.as_deref().map(|g| dir_bytes(Some(g), None));
    StorageFootprint {
        pending: false,
        stale: false,
        categories: StorageCategories { saves, save_states, packages, media, artwork, screenshots, shaders, themes, cores, firmware, logs, unpacked, compressed },
        writable_total_bytes,
        games_library_bytes,
    }
}

pub(super) fn finish_storage_walk(cache_lock: &Mutex<StorageCacheState>, walk_gen: u64, paths: &ResolvedStoragePaths, footprint: StorageFootprint) {
    let mut cache = cache_lock.lock().unwrap_or_else(|p| p.into_inner());
    if cache.active_gen == Some(walk_gen) {
        if cache.key.as_ref() == Some(paths) {
            cache.footprint = Some(footprint);
            cache.updated_at = Some(Instant::now());
        }
        cache.active_gen = None;
    }
}

pub(super) fn spawn_global_storage_refresh(cache_lock: &Mutex<StorageCacheState>, walk_gen: u64, paths: ResolvedStoragePaths) {
    let spawn = crate::diag::try_spawn_comm(
        "emu-sysinfo",
        "galaxia-storage-walk",
        crate::diag::ThreadRole::TelemetrySampler,
        move || {
            let _phase = crate::diag::phase_guard(crate::diag::ThreadPhase::DiskIo, walk_gen);
            let footprint = compute_storage_footprint(&paths);
            finish_storage_walk(storage_lock(), walk_gen, &paths, footprint);
        },
    );
    if spawn.is_err() {
        let mut cache = cache_lock.lock().unwrap_or_else(|p| p.into_inner());
        if cache.active_gen == Some(walk_gen) {
            cache.active_gen = None;
        }
    }
}

pub(super) fn resolve_storage_footprint_in<F>(cache_lock: &Mutex<StorageCacheState>, paths: &ResolvedStoragePaths, force_refresh: bool, async_only: bool, spawner: F) -> StorageFootprint
where
    F: FnOnce(&Mutex<StorageCacheState>, u64, ResolvedStoragePaths),
{
    let mut cache = cache_lock.lock().unwrap_or_else(|p| p.into_inner());
    let same_key = cache.key.as_ref() == Some(paths);
    if !same_key {
        cache.key = Some(paths.clone());
        cache.footprint = None;
        cache.updated_at = None;
        cache.active_gen = None;
    }
    let fresh = same_key && cache.updated_at.is_some_and(|t| t.elapsed() < STORAGE_CACHE_TTL);
    if !force_refresh && fresh {
        if let Some(fp) = &cache.footprint {
            return fp.clone();
        }
    }
    if async_only || (!force_refresh && cache.footprint.is_some()) {
        let to_spawn = if cache.active_gen.is_none() {
            cache.next_gen = cache.next_gen.wrapping_add(1).max(1);
            let walk_gen = cache.next_gen;
            cache.active_gen = Some(walk_gen);
            Some(walk_gen)
        } else {
            None
        };
        let reply = if let Some(mut fp) = cache.footprint.clone() {
            fp.stale = true;
            fp
        } else {
            StorageFootprint { pending: true, ..StorageFootprint::default() }
        };
        drop(cache);
        if let Some(walk_gen) = to_spawn {
            spawner(cache_lock, walk_gen, paths.clone());
        }
        return reply;
    }
    cache.next_gen = cache.next_gen.wrapping_add(1).max(1);
    let sync_gen = cache.next_gen;
    cache.active_gen = None;
    drop(cache);
    let footprint = compute_storage_footprint(paths);
    let mut cache = cache_lock.lock().unwrap_or_else(|p| p.into_inner());
    if cache.next_gen == sync_gen && cache.key.as_ref() == Some(paths) {
        cache.footprint = Some(footprint.clone());
        cache.updated_at = Some(Instant::now());
    }
    footprint
}
