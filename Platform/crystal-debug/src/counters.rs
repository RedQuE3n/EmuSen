//! Per-byte memory access counters with frame-recency heat-map ages (`EMUSEN_SESSION_COUNTERS_*`).

/// Per-byte tally summary for a single address or summed across a range.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CounterTotals {
    pub reads: u64,
    pub writes: u64,
    pub executes: u64,
    pub uninitialized_reads: u64,
    pub touched_bytes: usize,
}

/// One row returned by `COUNTERS_HOTTEST`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HotCounter {
    pub address: u32,
    pub reads: u64,
    pub writes: u64,
    pub executes: u64,
    pub uninitialized_reads: u64,
}

/// Viewport heat-map slice returned by `COUNTERS_SLICE`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CounterSlice {
    pub space: String,
    pub frame: u64,
    pub reads: Vec<u32>,
    pub writes: Vec<u32>,
    pub executes: Vec<u32>,
    pub write_age: Vec<i32>,
    pub read_age: Vec<i32>,
}

/// Tracks per-byte reads, writes, executes, uninitialized reads, and frame-recency ages for one memory space.
#[derive(Default)]
pub struct AccessCounterRegistry {
    armed: bool,
    space: String,
    size: usize,
    current_frame: u64,
    reads: Vec<u32>,
    writes: Vec<u32>,
    executes: Vec<u32>,
    uninit_reads: Vec<u32>,
    written_ever: Vec<bool>,
    last_write_frame: Vec<u64>,
    last_read_frame: Vec<u64>,
}

impl AccessCounterRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_armed(&self) -> bool {
        self.armed && self.size > 0
    }

    pub fn space(&self) -> &str {
        &self.space
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn frame(&self) -> u64 {
        self.current_frame
    }

    pub fn set_frame(&mut self, frame: i64) {
        self.current_frame = frame.max(0) as u64;
    }

    /// Arms per-byte counting on `space` of `size` bytes, reallocating tables if changed.
    pub fn arm(&mut self, space: &str, size: usize) -> bool {
        if size == 0 {
            return false;
        }
        let changed = !self.space.eq_ignore_ascii_case(space) || self.size != size;
        self.space = space.to_string();
        self.size = size;
        self.armed = true;
        if changed {
            self.reads = vec![0; size];
            self.writes = vec![0; size];
            self.executes = vec![0; size];
            self.uninit_reads = vec![0; size];
            self.written_ever = vec![false; size];
            self.last_write_frame = vec![0; size];
            self.last_read_frame = vec![0; size];
        }
        true
    }

    pub fn disarm(&mut self) {
        self.armed = false;
    }

    pub fn clear(&mut self) {
        self.reads.fill(0);
        self.writes.fill(0);
        self.executes.fill(0);
        self.uninit_reads.fill(0);
        self.written_ever.fill(false);
        self.last_write_frame.fill(0);
        self.last_read_frame.fill(0);
    }

    /// Records a write observed on `space` at `address` during `frame`.
    pub fn note_write(&mut self, space: &str, address: i32, frame: i64) {
        if !self.is_armed() || !self.space.eq_ignore_ascii_case(space) {
            return;
        }
        let idx = address as u32 as usize;
        if idx >= self.size {
            return;
        }
        let f = frame.max(0) as u64;
        self.current_frame = self.current_frame.max(f);
        self.writes[idx] = self.writes[idx].saturating_add(1);
        self.written_ever[idx] = true;
        self.last_write_frame[idx] = f.saturating_add(1);
    }

    /// Records a read observed on `space` at `address` during `frame`.
    pub fn note_read(&mut self, space: &str, address: i32, frame: i64) {
        if !self.is_armed() || !self.space.eq_ignore_ascii_case(space) {
            return;
        }
        let idx = address as u32 as usize;
        if idx >= self.size {
            return;
        }
        let f = frame.max(0) as u64;
        self.current_frame = self.current_frame.max(f);
        self.reads[idx] = self.reads[idx].saturating_add(1);
        if !self.written_ever[idx] {
            self.uninit_reads[idx] = self.uninit_reads[idx].saturating_add(1);
        }
        self.last_read_frame[idx] = f.saturating_add(1);
    }

    /// Records an instruction execution on `space` at `address`.
    pub fn note_execute(&mut self, space: &str, address: i32) {
        if !self.is_armed() || !self.space.eq_ignore_ascii_case(space) {
            return;
        }
        let idx = address as u32 as usize;
        if idx >= self.size {
            return;
        }
        self.executes[idx] = self.executes[idx].saturating_add(1);
    }

    pub fn at(&self, address: u32) -> CounterTotals {
        let idx = address as usize;
        if idx >= self.size {
            return CounterTotals::default();
        }
        let r = u64::from(self.reads[idx]);
        let w = u64::from(self.writes[idx]);
        let x = u64::from(self.executes[idx]);
        let u = u64::from(self.uninit_reads[idx]);
        CounterTotals { reads: r, writes: w, executes: x, uninitialized_reads: u, touched_bytes: usize::from(r + w + x > 0) }
    }

    pub fn totals(&self, address: u32, length: usize) -> CounterTotals {
        let mut out = CounterTotals::default();
        let start = address as usize;
        let end = start.saturating_add(length).min(self.size);
        for idx in start..end {
            let r = u64::from(self.reads[idx]);
            let w = u64::from(self.writes[idx]);
            let x = u64::from(self.executes[idx]);
            let u = u64::from(self.uninit_reads[idx]);
            out.reads += r;
            out.writes += w;
            out.executes += x;
            out.uninitialized_reads += u;
            if r + w + x > 0 {
                out.touched_bytes += 1;
            }
        }
        out
    }

    /// Returns the hottest addresses sorted descending by `"reads"`, `"writes"`, `"executes"`, or `"uninitialized"`.
    pub fn hottest(&self, sort: &str, limit: usize) -> Vec<HotCounter> {
        let mut rows: Vec<HotCounter> = (0..self.size)
            .filter_map(|i| {
                let (r, w, x, u) = (self.reads[i], self.writes[i], self.executes[i], self.uninit_reads[i]);
                let key = match sort {
                    "writes" => w,
                    "executes" => x,
                    "uninitialized" => u,
                    _ => r,
                };
                (key > 0).then_some(HotCounter {
                    address: i as u32,
                    reads: u64::from(r),
                    writes: u64::from(w),
                    executes: u64::from(x),
                    uninitialized_reads: u64::from(u),
                })
            })
            .collect();
        rows.sort_by(|a, b| {
            let ka = match sort {
                "writes" => a.writes,
                "executes" => a.executes,
                "uninitialized" => a.uninitialized_reads,
                _ => a.reads,
            };
            let kb = match sort {
                "writes" => b.writes,
                "executes" => b.executes,
                "uninitialized" => b.uninitialized_reads,
                _ => b.reads,
            };
            kb.cmp(&ka).then_with(|| a.address.cmp(&b.address))
        });
        rows.truncate(limit);
        rows
    }

    /// Returns up to `limit` untouched addresses in `[address .. address + length)`.
    pub fn untouched(&self, address: u32, length: usize, limit: usize) -> Vec<u32> {
        let start = address as usize;
        let end = start.saturating_add(length).min(self.size);
        let mut out = Vec::new();
        for idx in start..end {
            if self.reads[idx] == 0 && self.writes[idx] == 0 && self.executes[idx] == 0 {
                out.push(idx as u32);
                if out.len() >= limit {
                    break;
                }
            }
        }
        out
    }

    /// Returns per-byte counts and frame-recency ages (`-1` if never accessed, `0` if this frame) for a viewport slice.
    pub fn slice(&self, address: u32, length: usize) -> CounterSlice {
        let len = length.min(65_536);
        let mut reads = Vec::with_capacity(len);
        let mut writes = Vec::with_capacity(len);
        let mut executes = Vec::with_capacity(len);
        let mut write_age = Vec::with_capacity(len);
        let mut read_age = Vec::with_capacity(len);
        for off in 0..len {
            let idx = (address as usize).saturating_add(off);
            if idx < self.size {
                reads.push(self.reads[idx]);
                writes.push(self.writes[idx]);
                executes.push(self.executes[idx]);
                write_age.push(age_of(self.current_frame, self.last_write_frame[idx]));
                read_age.push(age_of(self.current_frame, self.last_read_frame[idx]));
            } else {
                reads.push(0);
                writes.push(0);
                executes.push(0);
                write_age.push(-1);
                read_age.push(-1);
            }
        }
        CounterSlice { space: self.space.clone(), frame: self.current_frame, reads, writes, executes, write_age, read_age }
    }
}

fn age_of(current_frame: u64, stamped_plus_one: u64) -> i32 {
    if stamped_plus_one == 0 {
        return -1;
    }
    let last = stamped_plus_one - 1;
    current_frame.saturating_sub(last).min(i32::MAX as u64) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counters_track_tallies_uninit_reads_and_frame_recency_ages() {
        let mut reg = AccessCounterRegistry::new();
        assert!(reg.arm("RAM", 64));
        reg.note_read("RAM", 0x10, 5);
        reg.note_write("RAM", 0x10, 5);
        reg.note_read("RAM", 0x10, 6);
        reg.note_write("RAM", 0x12, 8);
        reg.note_execute("RAM", 0x10);
        reg.set_frame(10);

        let at = reg.at(0x10);
        assert_eq!((at.reads, at.writes, at.executes, at.uninitialized_reads), (2, 1, 1, 1));

        let slice = reg.slice(0x10, 4);
        assert_eq!(slice.space, "RAM");
        assert_eq!(slice.frame, 10);
        assert_eq!(slice.reads, vec![2, 0, 0, 0]);
        assert_eq!(slice.writes, vec![1, 0, 1, 0]);
        assert_eq!(slice.executes, vec![1, 0, 0, 0]);
        assert_eq!(slice.read_age, vec![4, -1, -1, -1]);
        assert_eq!(slice.write_age, vec![5, -1, 2, -1]);

        let hot = reg.hottest("writes", 4);
        assert_eq!(hot.len(), 2);
        assert_eq!(hot[0].address, 0x10);
        assert_eq!(reg.untouched(0x10, 4, 4), vec![0x11, 0x13]);
    }
}
