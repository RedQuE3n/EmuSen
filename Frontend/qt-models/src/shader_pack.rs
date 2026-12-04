// Safe in-process Libretro slang-shaders zip extraction delegating to zip_extract.

use crate::zip_extract::{extract_zip_atomic, ExtractOptions};
use std::path::Path;

pub const LIBRETRO_SHADER_PACK_URL: &str = "https://buildbot.libretro.com/assets/frontend/shaders_slang.zip";
pub const MAX_SHADER_PACK_ENTRIES: usize = 25_000;
pub const MAX_SHADER_PACK_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExtractStats {
    pub files: usize,
    pub presets: usize,
    pub bytes: u64,
}

/// Validates and extracts `bytes` into `dest_pack_dir` via sibling staging and atomic swap.
pub fn extract_shader_pack_zip(bytes: &[u8], dest_pack_dir: &Path) -> Result<ExtractStats, String> {
    let opts = ExtractOptions { label: "shader pack", max_entries: MAX_SHADER_PACK_ENTRIES, max_bytes: MAX_SHADER_PACK_BYTES };
    let summary = extract_zip_atomic(bytes, dest_pack_dir, &opts, |_| Ok(()))?;
    let presets = summary.rel_paths.iter().filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("slangp"))).count();
    Ok(ExtractStats { files: summary.files, presets, bytes: summary.bytes })
}
