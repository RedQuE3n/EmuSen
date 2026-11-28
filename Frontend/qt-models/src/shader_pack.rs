// Safe in-process Libretro slang-shaders zip extraction with Zip Slip guards and atomic staging.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Cursor, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use zip::ZipArchive;

pub const LIBRETRO_SHADER_PACK_URL: &str = "https://buildbot.libretro.com/assets/frontend/shaders_slang.zip";
pub const MAX_SHADER_PACK_ENTRIES: usize = 25_000;
pub const MAX_SHADER_PACK_BYTES: u64 = 512 * 1024 * 1024;

static STAGING_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExtractStats {
    pub files: usize,
    pub presets: usize,
    pub bytes: u64,
}

struct TempDirGuard {
    path: Option<PathBuf>,
}

impl TempDirGuard {
    fn new(path: PathBuf) -> Self {
        Self { path: Some(path) }
    }

    fn disarm(&mut self) {
        self.path = None;
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        if let Some(dir) = self.path.take() {
            let _ = fs::remove_dir_all(dir);
        }
    }
}

fn validate_entry_path(raw_name: &str, enclosed: Option<PathBuf>) -> Result<PathBuf, String> {
    if raw_name.is_empty() || raw_name.contains('\0') || raw_name.starts_with(['/', '\\']) {
        return Err(format!("unsafe zip entry path: {raw_name}"));
    }
    let bytes = raw_name.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(format!("unsafe zip entry drive prefix: {raw_name}"));
    }
    if raw_name.split(['/', '\\']).any(|seg| seg == ".." || seg == ".") {
        return Err(format!("unsafe zip entry traversal: {raw_name}"));
    }
    let path = enclosed.ok_or_else(|| format!("unsafe zip entry path: {raw_name}"))?;
    if path.as_os_str().is_empty() || !path.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(format!("unsafe zip entry path: {raw_name}"));
    }
    Ok(path)
}

fn is_symlink_entry(is_symlink: bool, unix_mode: Option<u32>) -> bool {
    is_symlink || unix_mode.is_some_and(|m| (m & 0o170000) == 0o120000)
}

fn uniform_top_dir(entries: &[(usize, PathBuf)]) -> Option<OsString> {
    let first_root = match entries.first()?.1.components().collect::<Vec<_>>().as_slice() {
        [Component::Normal(top), _, ..] => (*top).to_os_string(),
        _ => return None,
    };
    let all_share = entries.iter().all(|(_, p)| {
        let mut comps = p.components();
        matches!(comps.next(), Some(Component::Normal(top)) if top == first_root.as_os_str()) && comps.next().is_some()
    });
    all_share.then_some(first_root)
}

fn copy_entry_bounded(reader: &mut impl Read, writer: &mut File, remaining: u64, name: &str) -> Result<u64, String> {
    let mut buf = [0u8; 64 * 1024];
    let mut written = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("corrupt zip entry {name}: {e}"))?;
        if n == 0 {
            return Ok(written);
        }
        written = written.checked_add(n as u64).ok_or_else(|| "shader pack uncompressed size overflow".to_owned())?;
        if written > remaining {
            return Err(format!("shader pack exceeds {MAX_SHADER_PACK_BYTES} uncompressed bytes"));
        }
        writer.write_all(&buf[..n]).map_err(|e| format!("could not write {name}: {e}"))?;
    }
}

fn sibling_dir(dest_pack_dir: &Path, kind: &str, seq: u64) -> Result<PathBuf, String> {
    let parent = dest_pack_dir.parent().ok_or_else(|| "missing shader pack parent directory".to_owned())?;
    let name = dest_pack_dir.file_name().and_then(|n| n.to_str()).filter(|n| !n.is_empty()).ok_or_else(|| "invalid shader pack directory".to_owned())?;
    Ok(parent.join(format!(".{name}.{kind}-{}-{seq}", std::process::id())))
}

fn check_dest_kind(dest_pack_dir: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(dest_pack_dir) {
        Ok(meta) if meta.file_type().is_symlink() => Err("shader pack destination is a symlink".to_owned()),
        Ok(meta) if !meta.file_type().is_dir() => Err("shader pack destination is not a directory".to_owned()),
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("could not inspect shader pack directory: {e}")),
    }
}

fn swap_staged_dir(staging_dir: &Path, dest_pack_dir: &Path, backup_dir: &Path) -> Result<(), String> {
    let had_existing = check_dest_kind(dest_pack_dir)?;
    if !had_existing {
        return fs::rename(staging_dir, dest_pack_dir).map_err(|e| format!("could not install staged shader pack: {e}"));
    }
    fs::rename(dest_pack_dir, backup_dir).map_err(|e| format!("could not back up existing shader pack: {e}"))?;
    if let Err(e) = fs::rename(staging_dir, dest_pack_dir) {
        let rollback = fs::rename(backup_dir, dest_pack_dir);
        return match rollback {
            Ok(()) => Err(format!("could not activate staged shader pack: {e}")),
            Err(rb) => Err(format!("could not activate staged shader pack ({e}); rollback failed ({rb})")),
        };
    }
    if let Err(e) = fs::remove_dir_all(backup_dir) {
        return Err(format!("shader pack installed, but could not remove backup folder: {e}"));
    }
    Ok(())
}

/// Validates and extracts `bytes` into `dest_pack_dir` via sibling staging and atomic swap.
pub fn extract_shader_pack_zip(bytes: &[u8], dest_pack_dir: &Path) -> Result<ExtractStats, String> {
    let _ = check_dest_kind(dest_pack_dir)?;
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("invalid shader pack zip: {e}"))?;
    if archive.len() > MAX_SHADER_PACK_ENTRIES {
        return Err(format!("shader pack has too many entries ({} > {MAX_SHADER_PACK_ENTRIES})", archive.len()));
    }
    if archive.has_duplicate_names() {
        return Err("shader pack zip contains duplicate entry names".to_owned());
    }
    let mut declared_bytes = 0u64;
    let mut file_entries = Vec::new();
    for index in 0..archive.len() {
        let entry = archive.by_index_data(index).map_err(|e| format!("could not read zip directory entry: {e}"))?;
        let raw_name = entry.name().map_err(|e| format!("invalid zip entry name: {e}"))?.into_owned();
        if is_symlink_entry(entry.is_symlink(), entry.unix_mode()) {
            return Err(format!("shader pack zip contains symlink entry: {raw_name}"));
        }
        let is_dir = entry.is_dir() || raw_name.ends_with(['/', '\\']);
        let trimmed = raw_name.trim_end_matches(['/', '\\']);
        let enclosed = if is_dir && trimmed.is_empty() {
            return Err(format!("unsafe zip entry path: {raw_name}"));
        } else {
            validate_entry_path(trimmed, entry.enclosed_name())?
        };
        declared_bytes = declared_bytes.checked_add(entry.size()).ok_or_else(|| "shader pack uncompressed size overflow".to_owned())?;
        if declared_bytes > MAX_SHADER_PACK_BYTES {
            return Err(format!("shader pack exceeds {MAX_SHADER_PACK_BYTES} uncompressed bytes"));
        }
        if !is_dir {
            file_entries.push((index, enclosed));
        }
    }
    if file_entries.is_empty() {
        return Err("shader pack zip contains no files".to_owned());
    }
    let strip_top = uniform_top_dir(&file_entries);
    let mut planned = Vec::with_capacity(file_entries.len());
    let mut seen = HashSet::with_capacity(file_entries.len());
    for (index, path) in file_entries {
        let rel = match strip_top.as_deref() {
            Some(top) => path.strip_prefix(top).map_err(|_| "unexpected entry outside top-level directory".to_owned())?.to_path_buf(),
            None => path,
        };
        if rel.as_os_str().is_empty() || !seen.insert(rel.clone()) {
            return Err("shader pack zip contains conflicting entry paths".to_owned());
        }
        planned.push((index, rel));
    }
    let parent = dest_pack_dir.parent().ok_or_else(|| "missing shader pack parent directory".to_owned())?;
    fs::create_dir_all(parent).map_err(|e| format!("could not create shaders directory: {e}"))?;
    let seq = STAGING_SEQ.fetch_add(1, Ordering::Relaxed);
    let staging_dir = sibling_dir(dest_pack_dir, "staging", seq)?;
    let backup_dir = sibling_dir(dest_pack_dir, "backup", seq)?;
    fs::create_dir(&staging_dir).map_err(|e| format!("could not create staging directory: {e}"))?;
    let mut staging_guard = TempDirGuard::new(staging_dir.clone());
    let mut stats = ExtractStats::default();
    for (index, rel) in planned {
        let out_path = staging_dir.join(&rel);
        if let Some(dir) = out_path.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("could not create directory {}: {e}", dir.display()))?;
        }
        let mut entry = archive.by_index(index).map_err(|e| format!("could not read zip entry {}: {e}", rel.display()))?;
        let mut file = OpenOptions::new().write(true).create_new(true).open(&out_path).map_err(|e| format!("could not create {}: {e}", rel.display()))?;
        let remaining = MAX_SHADER_PACK_BYTES.saturating_sub(stats.bytes);
        let written = copy_entry_bounded(&mut entry, &mut file, remaining, &rel.to_string_lossy())?;
        stats.bytes = stats.bytes.saturating_add(written);
        stats.files += 1;
        if rel.extension().is_some_and(|e| e.eq_ignore_ascii_case("slangp")) {
            stats.presets += 1;
        }
    }
    swap_staged_dir(&staging_dir, dest_pack_dir, &backup_dir)?;
    staging_guard.disarm();
    Ok(stats)
}
