//! A processor's debugger seam, fitted only while a debugger's frame runs: its breakpoints, the addresses it stepped
//! through for coverage, its stores, and where it stopped. The S-CPU is observed by the machine's own loop; the
//! SPC700 and the cartridge's processor run inside catch-ups and carry one of these. See VenusRT_Native.md §36.

use emusen_native::core::TraceRecord;

#[derive(Clone, Debug, Default)]
pub struct Probe {
    /// First and last address of each breakpoint, both included.
    pub breakpoints: Vec<(i32, i32)>,
    /// Every step's address kept in `steps`, for the coverage map.
    pub coverage: bool,
    pub steps: Vec<u32>,
    /// Stores as (address, value, the storing instruction's address), when a watch wants them.
    pub stores: Option<Vec<(u32, u8, u32)>>,
    /// Loads as (address, value, the loading instruction's address), when a read watch wants them.
    pub reads: Option<Vec<(u32, u8, u32)>>,
    /// Instruction trace state and buffered records when tracing this processor.
    pub trace: bool,
    pub trace_flags: u32,
    pub trace_limit: usize,
    pub trace_records: Vec<TraceRecord>,
    pub ring_full: bool,
    /// Last memory access captured for the current traced instruction: (addr, val, trace_rec flags).
    pub trace_mem: Option<(u32, u8, u32)>,
    /// APURAM CDL tracking marks (address, cdl_bits) when armed.
    pub cdl: bool,
    pub cdl_marks: Vec<(u32, u8)>,
    /// The address of the step the processor stands in front of, stopped by a breakpoint.
    pub halted: Option<u32>,
    /// The next step is taken without its check: the one a halt was resumed from.
    pub resume: bool,
    /// The step in progress, for stamping its stores, and the end of its fetched instruction bytes.
    pub at: u32,
    pub insn_end: u32,
}

impl Probe {
    /// Before the step at `pc`: true to stop in front of it.
    #[inline]
    pub fn before(&mut self, pc: u32) -> bool {
        if self.halted.is_some() || self.ring_full {
            return true;
        }
        if std::mem::take(&mut self.resume) {
        } else if self.breakpoints.iter().any(|&(first, last)| pc as i32 >= first && pc as i32 <= last) {
            self.halted = Some(pc);
            return true;
        }
        if self.trace && self.trace_records.len() >= self.trace_limit {
            self.ring_full = true;
            return true;
        }
        if self.coverage {
            self.steps.push(pc);
        }
        self.at = pc;
        self.insn_end = pc;
        self.trace_mem = None;
        false
    }

    #[inline]
    pub fn store(&mut self, address: u32, value: u8) {
        if let Some(log) = self.stores.as_mut() {
            log.push((address, value, self.at));
        }
        if self.trace && (self.trace_flags & emusen_native::debug::trace_cfg::MEMORY != 0) && self.trace_mem.is_none() {
            self.trace_mem = Some((address, value, emusen_native::debug::trace_rec::MEM_WRITE));
        }
        if self.cdl {
            self.cdl_marks.push((address, emusen_native::debug::cdl::DATA_WRITE as u8));
        }
    }

    #[inline]
    pub fn load(&mut self, address: u32, value: u8) {
        let is_fetch = self.insn_end > self.at && address >= self.at && address < self.insn_end;
        if let Some(log) = self.reads.as_mut() {
            log.push((address, value, self.at));
        }
        if !is_fetch && self.trace && (self.trace_flags & emusen_native::debug::trace_cfg::MEMORY != 0) && self.trace_mem.is_none() {
            self.trace_mem = Some((address, value, emusen_native::debug::trace_rec::MEM_READ));
        }
        if !is_fetch && self.cdl {
            self.cdl_marks.push((address, emusen_native::debug::cdl::DATA_READ as u8));
        }
    }
}
