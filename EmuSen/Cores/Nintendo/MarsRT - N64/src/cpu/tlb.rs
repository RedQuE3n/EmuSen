//! The VR4300's TLB, `Cpu.Tlb`: thirty-two entries as the C# `TlbEntry` struct holds them.

use crate::state::{State, StateReader, StateResult, StateWriter};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct TlbEntry {
    pub entry_hi: u64,
    pub entry_lo0: u64,
    pub entry_lo1: u64,
    pub page_mask: u64,
}

impl State for TlbEntry {
    type Error = crate::state::StateError;
    fn write_state(&self, w: &mut StateWriter) {
        w.u64("EntryHi", self.entry_hi);
        w.u64("EntryLo0", self.entry_lo0);
        w.u64("EntryLo1", self.entry_lo1);
        w.u64("PageMask", self.page_mask);
    }

    fn read_state(&mut self, r: &mut StateReader) -> StateResult {
        self.entry_hi = r.u64()?; // EntryHi
        self.entry_lo0 = r.u64()?; // EntryLo0
        self.entry_lo1 = r.u64()?; // EntryLo1
        self.page_mask = r.u64()?; // PageMask
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Tlb {
    pub entries: [TlbEntry; 32],
}

impl State for Tlb {
    type Error = crate::state::StateError;
    fn write_state(&self, w: &mut StateWriter) {
        w.structures("Entries", &self.entries);
    }

    fn read_state(&mut self, r: &mut StateReader) -> StateResult {
        r.structures(&mut self.entries)?; // Entries
        Ok(())
    }
}

pub const ENTRY_LO_GLOBAL: u64 = 1 << 0;
pub const ENTRY_LO_VALID: u64 = 1 << 1;
pub const ENTRY_LO_DIRTY: u64 = 1 << 2;
/// `EntryLoKept`: twenty frame bits and the cache, dirty and valid flags.
pub const ENTRY_LO_KEPT: u64 = 0x03FF_FFFE;
/// `MatchedBits`: the region bits and a forty-bit page number.
pub const MATCHED_BITS: u64 = 0xC000_00FF_FFFF_FFFF;

/// `TlbResult`, with the mapped address carried by its variant.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TlbResult {
    Missing,
    Invalid,
    NotWritable,
    Mapped(u32),
}

/// Direct-mapped 4,096-entry (32 KiB) Soft-TLB table size and bit masks.
pub const SOFT_TLB_BITS: u32 = 12;
pub const SOFT_TLB_ENTRIES: usize = 1 << SOFT_TLB_BITS;
pub const SOFT_TLB_MASK: usize = SOFT_TLB_ENTRIES - 1;
/// Sentinel with bit 11 set, impossible for any valid page-aligned virtual tag.
pub const SOFT_TLB_INVALID: u64 = 0x800;
/// Maximum RDRAM span (8 MiB = 2,048 4 KiB pages) addressable by the 11-bit page field.
const MAX_RDRAM_BYTES: u32 = 0x0080_0000;

#[repr(align(64))]
struct SoftTlbPage([u64; SOFT_TLB_ENTRIES]);

struct SoftTlbTables {
    read: SoftTlbPage,
    write: SoftTlbPage,
}

/// Separate read and write 32 KiB direct-mapped Soft-TLB caches for mapped RDRAM pages.
pub struct SoftTlb {
    tables: Box<SoftTlbTables>,
    rdram_len: u32,
    populated: bool,
}

impl Default for SoftTlb {
    fn default() -> Self {
        Self::with_rdram_len(0)
    }
}

impl Clone for SoftTlb {
    fn clone(&self) -> Self {
        Self::with_rdram_len(self.rdram_len)
    }
}

impl std::fmt::Debug for SoftTlb {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SoftTlb {{ rdram_len: {}, populated: {} }}", self.rdram_len, self.populated)
    }
}

impl SoftTlb {
    pub fn with_rdram_len(rdram_len: u32) -> Self {
        SoftTlb {
            tables: Box::new(SoftTlbTables {
                read: SoftTlbPage([SOFT_TLB_INVALID; SOFT_TLB_ENTRIES]),
                write: SoftTlbPage([SOFT_TLB_INVALID; SOFT_TLB_ENTRIES]),
            }),
            rdram_len: rdram_len.min(MAX_RDRAM_BYTES),
            populated: false,
        }
    }

    #[inline(always)]
    pub fn index(address: u64) -> usize {
        let vpn = address >> 12;
        ((vpn ^ (vpn >> 4)) as usize) & SOFT_TLB_MASK
    }

    #[inline(always)]
    fn pack(address: u64, physical: u32) -> u64 {
        (address & !0xFFF) | ((physical >> 12) as u64)
    }

    #[inline(always)]
    pub fn rdram_len(&self) -> u32 {
        self.rdram_len
    }

    #[inline]
    pub fn set_rdram_len(&mut self, len: u32) {
        let clamped = len.min(MAX_RDRAM_BYTES);
        if self.rdram_len != clamped {
            self.rdram_len = clamped;
            self.invalidate();
        }
    }

    #[inline(always)]
    pub fn read_ptr(&self) -> *const u64 {
        self.tables.read.0.as_ptr()
    }

    #[inline(always)]
    pub fn write_ptr(&self) -> *const u64 {
        self.tables.write.0.as_ptr()
    }

    #[inline(always)]
    pub fn lookup(&self, address: u64, store: bool) -> Option<u32> {
        let idx = Self::index(address);
        let table = if store { &self.tables.write.0 } else { &self.tables.read.0 };
        let entry = table[idx];
        if (entry & !0x7FF) == (address & !0xFFF) {
            return Some((((entry & 0x7FF) as u32) << 12) | (address as u32 & 0xFFF));
        }
        None
    }

    #[inline(always)]
    pub fn insert(&mut self, address: u64, physical: u32, writable: bool) {
        if physical >= self.rdram_len {
            return;
        }
        debug_assert!((physical >> 12) < 0x800);
        let idx = Self::index(address);
        let entry = Self::pack(address, physical);
        if self.tables.read.0[idx] != entry {
            self.tables.read.0[idx] = entry;
            self.populated = true;
        }
        if writable && self.tables.write.0[idx] != entry {
            self.tables.write.0[idx] = entry;
            self.populated = true;
        }
    }

    #[inline]
    pub fn invalidate(&mut self) {
        if self.populated {
            self.tables.read.0.fill(SOFT_TLB_INVALID);
            self.tables.write.0.fill(SOFT_TLB_INVALID);
            self.populated = false;
        }
    }

    /// Invalidates only the 4 KiB slots covered by a small narrow-mode TLB pair (up to 64 KiB half-pages).
    #[inline]
    pub fn invalidate_narrow_pair(&mut self, entry_hi: u64, page_mask: u64) {
        if !self.populated {
            return;
        }
        let pair_mask = page_mask | 0x1FFF;
        if (pair_mask & (pair_mask + 1)) != 0 || pair_mask > 0x0001_FFFF {
            self.invalidate();
            return;
        }
        let base = ((entry_hi as u32) & !(pair_mask as u32)) as i32 as i64 as u64;
        let pages = (pair_mask + 1) >> 12;
        for p in 0..pages {
            let idx = Self::index(base.wrapping_add(p << 12));
            self.tables.read.0[idx] = SOFT_TLB_INVALID;
            self.tables.write.0[idx] = SOFT_TLB_INVALID;
        }
    }
}

impl Tlb {
    /// `PairedPageMask`: each pair of mask bits is decided by its higher bit alone.
    pub fn paired_page_mask(raw: u64) -> u64 {
        let higher = raw & 0x0155_4000;
        higher | (higher >> 1)
    }

    #[inline(always)]
    fn translate_inner(&self, address: u64, asid: u64, store: bool) -> (TlbResult, bool, usize, u64) {
        for (idx, entry) in self.entries.iter().enumerate() {
            let pair_mask = entry.page_mask | 0x1FFF;
            let page_mask = pair_mask >> 1;
            if ((address ^ entry.entry_hi) & !pair_mask & MATCHED_BITS) != 0 {
                continue;
            }
            let global = (entry.entry_lo0 & entry.entry_lo1 & ENTRY_LO_GLOBAL) != 0;
            if !global && (entry.entry_hi & 0xFF) != (asid & 0xFF) {
                continue;
            }
            let half = if address & (page_mask + 1) != 0 { entry.entry_lo1 } else { entry.entry_lo0 };
            if half & ENTRY_LO_VALID == 0 {
                return (TlbResult::Invalid, false, idx, page_mask);
            }
            let dirty = half & ENTRY_LO_DIRTY != 0;
            if store && !dirty {
                return (TlbResult::NotWritable, false, idx, page_mask);
            }
            let frame = ((half >> 6) & 0x00FF_FFFF) << 12;
            let physical = ((frame & !page_mask) | (address & page_mask)) as u32;
            return (TlbResult::Mapped(physical), dirty, idx, page_mask);
        }
        (TlbResult::Missing, false, 0, 0xFFF)
    }

    /// `TryTranslate`, the entries searched in order.
    pub fn try_translate(&self, address: u64, asid: u64, store: bool) -> TlbResult {
        self.translate_inner(address, asid, store).0
    }

    /// `TryTranslate` returning both the translation result and whether the matched page is writable.
    pub fn try_translate_detail(&self, address: u64, asid: u64, store: bool) -> (TlbResult, bool) {
        let (result, dirty, _, _) = self.translate_inner(address, asid, store);
        (result, dirty)
    }

    /// `TryTranslate` returning the largest contiguous, unshadowed page mask around `address`.
    pub fn try_translate_sized(&self, address: u64, asid: u64, store: bool) -> (TlbResult, u32) {
        let (result, _, idx, page_mask) = self.translate_inner(address, asid, store);
        let TlbResult::Mapped(_) = result else {
            return (result, 0xFFF);
        };
        let bits = (!page_mask).trailing_zeros().min(24);
        let mut mask = (1u32 << bits) - 1;
        if mask > 0xFFF {
            for prev in &self.entries[..idx] {
                let prev_global = (prev.entry_lo0 & prev.entry_lo1 & ENTRY_LO_GLOBAL) != 0;
                if !prev_global && (prev.entry_hi & 0xFF) != (asid & 0xFF) {
                    continue;
                }
                let prev_pair = prev.page_mask | 0x1FFF;
                let diff = (address ^ prev.entry_hi) & !prev_pair & MATCHED_BITS;
                if diff != 0 {
                    let hi_bit = 63 - diff.leading_zeros();
                    if hi_bit < 32 {
                        mask &= (1u32 << hi_bit) - 1;
                    }
                }
            }
            mask = mask.max(0xFFF);
        }
        (result, mask)
    }

    /// `Probe`: only whether something matches, usable or not.
    pub fn probe(&self, entry_hi: u64) -> i32 {
        for (i, entry) in self.entries.iter().enumerate() {
            let pair_mask = entry.page_mask | 0x1FFF;
            if ((entry_hi ^ entry.entry_hi) & !pair_mask & MATCHED_BITS) != 0 {
                continue;
            }
            let global = (entry.entry_lo0 & entry.entry_lo1 & ENTRY_LO_GLOBAL) != 0;
            if !global && (entry.entry_hi & 0xFF) != (entry_hi & 0xFF) {
                continue;
            }
            return i as i32;
        }
        -1
    }
}
