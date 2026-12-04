//! 8-bit Code/Data Logger bitmap manager, statistics, slicing, and `.cdl` import/export.

use crate::info::Info;
use emusen_core_host::Machine;
use emusen_native::core::caps;
use emusen_native::debug::{cdl, cdl_cfg, cdl_write};
use std::collections::BTreeMap;

/// Summary statistics for one memory space's 8-bit CDL bitmap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CdlSpaceStats {
    pub space: String,
    pub size: usize,
    pub armed: bool,
    pub code_bytes: usize,
    pub data_bytes: usize,
    pub drawn_bytes: usize,
    pub pcm_bytes: usize,
    pub unreached_bytes: usize,
    pub sub_entries: usize,
    pub jump_targets: usize,
}

/// Manages per-space 8-bit Code/Data Logger arming and `.cdl` persistence.
#[derive(Default)]
pub struct CdlManager {
    armed_spaces: BTreeMap<u32, bool>,
}

impl CdlManager {
    pub fn new() -> Self {
        Self { armed_spaces: BTreeMap::new() }
    }

    pub fn is_any_armed(&self) -> bool {
        self.armed_spaces.values().any(|&a| a)
    }

    pub fn is_armed(&self, space_id: u32) -> bool {
        self.armed_spaces.get(&space_id).copied().unwrap_or(false)
    }

    /// Arms CDL classification recording on `space_id`.
    pub fn arm(&mut self, machine: &mut Machine, space_id: u32) -> Result<(), (i32, String)> {
        if !machine.library().claims(caps::DEBUG_CDL) {
            return Err((-1103, "This core does not support Code/Data Logging.".to_string()));
        }
        machine
            .debug_set_cdl(space_id, cdl_cfg::ARM)
            .map_err(|c| (c, machine.words(i64::from(c))))?;
        self.armed_spaces.insert(space_id, true);
        Ok(())
    }

    /// Disarms CDL classification recording on `space_id` without clearing recorded bits.
    pub fn disarm(&mut self, machine: &mut Machine, space_id: u32) -> Result<(), (i32, String)> {
        if !machine.library().claims(caps::DEBUG_CDL) {
            return Err((-1103, "This core does not support Code/Data Logging.".to_string()));
        }
        machine
            .debug_set_cdl(space_id, 0)
            .map_err(|c| (c, machine.words(i64::from(c))))?;
        self.armed_spaces.insert(space_id, false);
        Ok(())
    }

    /// Zeroes the CDL bitmap on `space_id`, preserving its current armed state.
    pub fn clear(&mut self, machine: &mut Machine, space_id: u32) -> Result<(), (i32, String)> {
        if !machine.library().claims(caps::DEBUG_CDL) {
            return Err((-1103, "This core does not support Code/Data Logging.".to_string()));
        }
        let flags = if self.is_armed(space_id) { cdl_cfg::ARM | cdl_cfg::CLEAR } else { cdl_cfg::CLEAR };
        machine
            .debug_set_cdl(space_id, flags)
            .map_err(|c| (c, machine.words(i64::from(c))))?;
        Ok(())
    }

    /// Re-pushes armed CDL spaces to the core.
    pub fn sync_to_machine(&self, machine: &mut Machine) {
        if !machine.library().claims(caps::DEBUG_CDL) {
            return;
        }
        for (&space_id, &armed) in &self.armed_spaces {
            if armed {
                let _ = machine.debug_set_cdl(space_id, cdl_cfg::ARM);
            }
        }
    }

    /// Reads a raw `length`-byte slice of CDL flags from `space_id` at `address`, zero-padding past bitmap end.
    pub fn slice(&self, machine: &Machine, space_id: u32, address: u32, length: usize) -> Result<Vec<u8>, (i32, String)> {
        if !machine.library().claims(caps::DEBUG_CDL) {
            return Err((-1103, "This core does not support Code/Data Logging.".to_string()));
        }
        let mut out = vec![0u8; length];
        if length > 0 {
            let _ = machine
                .debug_cdl_read(space_id, address, &mut out)
                .map_err(|c| (c, machine.words(i64::from(c))))?;
        }
        Ok(out)
    }

    /// Reads the entire CDL bitmap for `space_id`.
    pub fn read_all(&self, machine: &Machine, space_id: u32) -> Result<Vec<u8>, (i32, String)> {
        if !machine.library().claims(caps::DEBUG_CDL) {
            return Err((-1103, "This core does not support Code/Data Logging.".to_string()));
        }
        let size = machine.debug_cdl_size(space_id).map_err(|c| (c, machine.words(i64::from(c))))?;
        let mut out = vec![0u8; size];
        if size > 0 {
            let got = machine.debug_cdl_read(space_id, 0, &mut out).map_err(|c| (c, machine.words(i64::from(c))))?;
            out.truncate(got.min(size));
        }
        Ok(out)
    }

    /// Writes a `.cdl` file from `space_id`'s full bitmap, returning the byte count written.
    pub fn export_file(&self, machine: &Machine, space_id: u32, path: &str) -> Result<usize, (i32, String)> {
        let bytes = self.read_all(machine, space_id)?;
        if let Some(parent) = std::path::Path::new(path).parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| (-1108, format!("{path}: {e}")))?;
            }
        }
        std::fs::write(path, &bytes).map_err(|e| (-1108, format!("{path}: {e}")))?;
        Ok(bytes.len())
    }

    /// Imports raw `.cdl` bytes from `path` into `space_id`, overwriting or OR-merging them.
    pub fn import_file(&mut self, machine: &mut Machine, space_id: u32, path: &str, merge: bool) -> Result<usize, (i32, String)> {
        if !machine.library().claims(caps::DEBUG_CDL) {
            return Err((-1103, "This core does not support Code/Data Logging.".to_string()));
        }
        let bytes = std::fs::read(path).map_err(|e| (-1104, format!("{path}: {e}")))?;
        let mode = if merge { cdl_write::OR } else { cdl_write::SET };
        let applied = machine
            .debug_cdl_write(space_id, 0, &bytes, mode)
            .map_err(|c| (c, machine.words(i64::from(c))))?;
        Ok(applied)
    }

    /// Computes classification tallies for one named space or all spaces tracked by the core.
    pub fn status(&self, machine: &Machine, info: &Info, space_filter: Option<u32>) -> (bool, Vec<CdlSpaceStats>) {
        if !machine.library().claims(caps::DEBUG_CDL) {
            return (false, Vec::new());
        }
        let mut out = Vec::new();
        for sp in &info.spaces {
            if space_filter.is_some_and(|want| want != sp.id) {
                continue;
            }
            let armed = self.is_armed(sp.id);
            let Ok(size) = machine.debug_cdl_size(sp.id) else { continue };
            if space_filter.is_none() && !armed && size == 0 {
                continue;
            }
            let mut bitmap = vec![0u8; size];
            if size > 0 {
                let got = machine.debug_cdl_read(sp.id, 0, &mut bitmap).unwrap_or(0);
                bitmap.truncate(got.min(size));
            }
            out.push(tally_bitmap(&sp.name, armed, &bitmap));
        }
        (true, out)
    }
}

/// Computes per-category byte counts from a raw 8-bit `EMUSEN_CDL_*` bitmap.
pub fn tally_bitmap(space: &str, armed: bool, bitmap: &[u8]) -> CdlSpaceStats {
    let mut stats = CdlSpaceStats {
        space: space.to_string(),
        size: bitmap.len(),
        armed,
        code_bytes: 0,
        data_bytes: 0,
        drawn_bytes: 0,
        pcm_bytes: 0,
        unreached_bytes: 0,
        sub_entries: 0,
        jump_targets: 0,
    };
    let code_mask = (cdl::EXEC_OPCODE | cdl::EXEC_OPERAND) as u8;
    let data_mask = (cdl::DATA_READ | cdl::DATA_WRITE) as u8;
    for &b in bitmap {
        if b == 0 {
            stats.unreached_bytes += 1;
            continue;
        }
        if b & code_mask != 0 {
            stats.code_bytes += 1;
        }
        if b & data_mask != 0 {
            stats.data_bytes += 1;
        }
        if b & (cdl::DRAWN_PPU as u8) != 0 {
            stats.drawn_bytes += 1;
        }
        if b & (cdl::PCM_AUDIO as u8) != 0 {
            stats.pcm_bytes += 1;
        }
        if b & (cdl::SUB_ENTRY as u8) != 0 {
            stats.sub_entries += 1;
        }
        if b & (cdl::JUMP_TARGET as u8) != 0 {
            stats.jump_targets += 1;
        }
    }
    stats
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tally_bitmap_counts_every_cdl_classification_bit() {
        let bitmap = [
            0x00,
            (cdl::EXEC_OPCODE | cdl::SUB_ENTRY) as u8,
            (cdl::EXEC_OPERAND | cdl::JUMP_TARGET) as u8,
            (cdl::DATA_READ | cdl::DRAWN_PPU) as u8,
            (cdl::DATA_WRITE | cdl::PCM_AUDIO) as u8,
        ];
        let s = tally_bitmap("PRGROM", true, &bitmap);
        assert_eq!(s.space, "PRGROM");
        assert_eq!(s.size, 5);
        assert!(s.armed);
        assert_eq!(s.unreached_bytes, 1);
        assert_eq!(s.code_bytes, 2);
        assert_eq!(s.data_bytes, 2);
        assert_eq!(s.drawn_bytes, 1);
        assert_eq!(s.pcm_bytes, 1);
        assert_eq!(s.sub_entries, 1);
        assert_eq!(s.jump_targets, 1);
    }
}
