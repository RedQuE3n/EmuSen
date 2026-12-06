//! Pre-decoded RSP superblocks keyed by IMEM generation, plus event-horizon and poll-loop metadata.

#[cfg(target_arch = "x86_64")]
use super::simd::{SHUFFLED, WHOLE};
use super::{Memory, PC_MASK, Rsp, VECTOR_OPERATION, rd, rs, rt};
use crate::memory::sp::Lent;

/// Instruction memory in words.
pub const WORDS: usize = 1024;
/// Maximum instructions cached in a single superblock (including branch and pure delay slot).
pub const MAX_BLOCK_OPS: usize = 16;
/// Maximum loop length eligible for poll-safe backward-loop tagging.
pub const POLL_LOOP_MAX: u8 = 8;

const EVENT: u32 = 1 << 8;
const BRANCH: u32 = 1 << 9;
const NOP_OP: u32 = 1 << 10;

const SLOT_IDX_MASK: u16 = 0x3FF;
const SLOT_NOP_BIT: u16 = 1 << 15;

/// Maximum deferred RSP steps tracked per IMEM word before an event or unknown target.
const HORIZON_MAX: u8 = 255;
const KIND_PURE: u8 = 0;
const KIND_EVENT: u8 = 1;
const KIND_DYNAMIC: u8 = 2;
const KIND_JUMP: u8 = 3;
const KIND_BRANCH: u8 = 4;

/// One instruction's handler, given the big-endian decoded word; it neither fetches nor moves PC.
pub type Handler = unsafe fn(&mut Rsp<Lent<'_>>, u32);

#[derive(Clone, Copy, Debug)]
#[repr(C, align(16))]
pub struct Entry {
    handler: Handler,
    word: u32,
    info: u32,
}

/// How an `RspBlock` terminates after its straight-line pure prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
enum TermKind {
    Straight = 0,
    ToEvent = 1,
    StepOne = 2,
    Jump = 3,
    Jal = 4,
    Jr = 5,
    Jalr = 6,
    Beq = 7,
    Bne = 8,
    Blez = 9,
    Bgtz = 10,
    Bltz = 11,
    Bgez = 12,
    Bltzal = 13,
    Bgezal = 14,
}

/// Pre-decoded straight-line RSP superblock up to a branch+delay-slot, event, or `MAX_BLOCK_OPS`.
#[derive(Clone, Copy, Debug)]
#[repr(C, align(16))]
pub struct RspBlock {
    epoch: u32,
    taken_pc: u16,
    fallthrough_pc: u16,
    slot_info: u16,
    rs: u8,
    rt_or_rd: u8,
    exec_len: u8,
    total_len: u8,
    term: TermKind,
    poll_loop_len: u8,
}

const _: () = assert!(std::mem::size_of::<RspBlock>() == 16);

impl RspBlock {
    const EMPTY: Self = Self {
        epoch: 0,
        taken_pc: 0,
        fallthrough_pc: 0,
        slot_info: SLOT_NOP_BIT,
        rs: 0,
        rt_or_rd: 0,
        exec_len: 0,
        total_len: 0,
        term: TermKind::Straight,
        poll_loop_len: 0,
    };

    /// Passive metadata: `Some(len)` when `[taken_pc..=delay_slot]` is a `<= 8`-insn read-only loop.
    #[inline(always)]
    pub fn poll_safe_loop(&self) -> Option<u8> {
        (self.poll_loop_len != 0).then_some(self.poll_loop_len)
    }

    #[inline(always)]
    pub fn pure_len(&self) -> u8 {
        match self.term {
            TermKind::Straight | TermKind::ToEvent => self.total_len,
            TermKind::StepOne => 0,
            _ => self.total_len - 2,
        }
    }

    #[inline(always)]
    pub fn total_len(&self) -> u8 {
        self.total_len
    }

    #[inline(always)]
    pub fn taken_pc(&self) -> u32 {
        self.taken_pc as u32
    }

    #[inline(always)]
    pub fn fallthrough_pc(&self) -> u32 {
        self.fallthrough_pc as u32
    }
}

/// Generation-stamped RSP superblock and event-horizon cache; excluded from save states.
#[derive(Clone)]
pub struct Decoded {
    pub on: bool,
    entries: Box<[Entry; WORDS]>,
    blocks: Box<[RspBlock; WORDS]>,
    imem_gen: u64,
    block_epoch: u32,
    simd_mode: bool,
    horizon: Box<[u8; WORDS]>,
    horizon_kind: Box<[u8; WORDS]>,
    horizon_dirty: bool,
    /// Entries decoded since the table was made, for measurement.
    pub decodes: u64,
}

impl std::fmt::Debug for Decoded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Decoded {{ on: {}, imem_gen: {}, decodes: {} }}", self.on, self.imem_gen, self.decodes)
    }
}

/// The default: on, unless `EMUSEN_MARSRT_RSP_BLOCKS=0`.
pub fn default_on() -> bool {
    static DEFAULT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *DEFAULT.get_or_init(|| std::env::var("EMUSEN_MARSRT_RSP_BLOCKS").map_or(true, |v| v != "0"))
}

impl Default for Decoded {
    fn default() -> Self {
        let simd_mode = super::simd_default();
        Decoded {
            on: default_on(),
            entries: Box::new([decode(0, simd_mode); WORDS]),
            blocks: Box::new([RspBlock::EMPTY; WORDS]),
            imem_gen: 1,
            block_epoch: 1,
            simd_mode,
            horizon: Box::new([0; WORDS]),
            horizon_kind: Box::new([KIND_PURE; WORDS]),
            horizon_dirty: true,
            decodes: 0,
        }
    }
}

#[inline(always)]
fn raw_at(imem: &[u8; 4096], at: usize) -> u32 {
    u32::from_ne_bytes(imem[at..at + 4].try_into().unwrap())
}

#[inline(always)]
fn pure(info: u32) -> bool {
    info & (EVENT | BRANCH) == 0
}

impl Decoded {
    /// Current IMEM mutation generation; bumped on every IMEM write, DMA, load_state, or boot.
    #[inline(always)]
    pub fn imem_gen(&self) -> u64 {
        self.imem_gen
    }

    /// Returns the cached `RspBlock` starting at `pc`, building it lazily for the current `imem_gen`.
    #[inline]
    pub fn block_at(&mut self, pc: u32, imem: &[u8; 4096]) -> &RspBlock {
        let idx = ((pc & PC_MASK) >> 2) as usize;
        let epoch = self.block_epoch;
        if self.blocks[idx].epoch != epoch {
            self.build_block(idx, imem, epoch);
        }
        &self.blocks[idx]
    }

    /// Returns `poll_safe_loop` metadata for the superblock starting at `pc`.
    #[inline]
    pub fn poll_safe_loop_at(&mut self, pc: u32, imem: &[u8; 4096]) -> Option<u8> {
        self.block_at(pc, imem).poll_safe_loop()
    }

    /// Switches cached vector handlers when `r.m.simd()` changes (used by differential tests).
    #[cold]
    #[inline(never)]
    fn sync_simd_mode(&mut self, simd: bool) {
        self.simd_mode = simd;
        for e in self.entries.iter_mut() {
            e.handler = handler(e.word, simd);
        }
        self.invalidate_horizon();
    }

    /// `Rsp::step` through the table: one instruction unless it is an event, which is left unrun.
    #[inline(always)]
    pub fn step(&mut self, r: &mut Rsp<Lent<'_>>) -> bool {
        let simd = r.m.simd();
        if simd != self.simd_mode {
            self.sync_simd_mode(simd);
        }
        let at = (r.m.pc() & PC_MASK) as usize;
        let index = at >> 2;
        let word = u32::from_be(raw_at(r.m.imem, at));
        let mut e = self.entries[index];
        if e.word != word {
            e = self.redecode_entry(index, word);
        }
        if e.info & EVENT != 0 {
            return false;
        }
        let next = r.m.next_pc();
        r.m.set_pc(next);
        r.m.set_next_pc((next + 4) & PC_MASK);
        // SAFETY: SIMD handlers are installed only when `self.simd_mode == r.m.simd() == true`.
        unsafe { (e.handler)(r, e.word) };
        true
    }

    /// Steps any pending delay-slot instructions until `next_pc == (pc + 4) & PC_MASK` or an event/budget hit.
    #[cold]
    #[inline(never)]
    fn step_delay_slots(&mut self, r: &mut Rsp<Lent<'_>>, left: &mut u64) -> bool {
        while r.m.next_pc() != ((r.m.pc() & PC_MASK).wrapping_add(4) & PC_MASK) {
            if !self.step(r) {
                return false;
            }
            *left -= 1;
            if *left == 0 {
                return false;
            }
        }
        true
    }

    /// `Rsp::run` through cached `RspBlock` superblocks, validating `imem_gen` once per entry.
    pub fn run(&mut self, r: &mut Rsp<Lent<'_>>, budget: u64) -> u64 {
        let mut unused = None;
        self.run_in::<false>(r, budget, u32::MAX, &mut unused)
    }

    /// `Rsp::run` with Byte-face poll-loop detection, returning early on a poll-safe backward branch.
    pub fn run_poll(&mut self, r: &mut Rsp<Lent<'_>>, budget: u64, skip_pc: u32) -> (u64, Option<(u32, u8)>) {
        let mut hit = None;
        let ran = self.run_in::<true>(r, budget, skip_pc, &mut hit);
        (ran, hit)
    }

    fn run_in<const POLL: bool>(&mut self, r: &mut Rsp<Lent<'_>>, budget: u64, skip_pc: u32, poll_hit: &mut Option<(u32, u8)>) -> u64 {
        if r.m.halted() != 0 || budget == 0 {
            return 0;
        }
        let simd = r.m.simd();
        if simd != self.simd_mode {
            self.sync_simd_mode(simd);
        }
        let mut left = budget;
        if r.m.next_pc() != ((r.m.pc() & PC_MASK).wrapping_add(4) & PC_MASK) {
            if !self.step_delay_slots(r, &mut left) {
                return budget - left;
            }
        }

        let mut epoch = self.block_epoch;
        let mut pc = r.m.pc() & PC_MASK;
        while left > 0 {
            let idx = (pc >> 2) as usize;
            // SAFETY: `idx < WORDS` because `pc` is masked by `PC_MASK`.
            if unsafe { self.blocks.get_unchecked(idx).epoch } != epoch {
                self.build_block(idx, r.m.imem, epoch);
            }
            let block = unsafe { self.blocks.get_unchecked(idx) };
            let total = block.total_len as u64;
            if left < total {
                let copy = *block;
                self.run_partial(r, &copy, idx, pc, left);
                return budget;
            }

            let exec_n = block.exec_len as usize;
            if exec_n > 0 {
                // SAFETY: `build_block` bounds `idx + exec_len <= WORDS`.
                unsafe {
                    let base = self.entries.as_ptr().add(idx);
                    ((*base).handler)(r, (*base).word);
                    if exec_n > 1 {
                        let e1 = base.add(1);
                        ((*e1).handler)(r, (*e1).word);
                        if exec_n > 2 {
                            let e2 = base.add(2);
                            ((*e2).handler)(r, (*e2).word);
                            if exec_n > 3 {
                                let mut cur = base.add(3);
                                let end = base.add(exec_n);
                                while cur < end {
                                    ((*cur).handler)(r, (*cur).word);
                                    cur = cur.add(1);
                                }
                            }
                        }
                    }
                }
            }

            let term = block.term;
            if term == TermKind::Straight {
                left -= total;
                pc = block.fallthrough_pc as u32;
                continue;
            }
            if term == TermKind::ToEvent {
                left -= total;
                let end_pc = block.fallthrough_pc as u32;
                r.m.set_pc(end_pc);
                r.m.set_next_pc((end_pc + 4) & PC_MASK);
                return budget - left;
            }
            if term == TermKind::StepOne {
                r.m.set_pc(pc);
                r.m.set_next_pc((pc + 4) & PC_MASK);
                if !self.step(r) {
                    return budget - left;
                }
                left -= 1;
                if left == 0 || !self.step_delay_slots(r, &mut left) {
                    return budget - left;
                }
                epoch = self.block_epoch;
                pc = r.m.pc() & PC_MASK;
                continue;
            }

            let dest = eval_branch(r, block);
            let slot_info = block.slot_info;
            if slot_info & SLOT_NOP_BIT == 0 {
                // SAFETY: `slot_info & SLOT_IDX_MASK < WORDS`.
                unsafe {
                    let slot = self.entries.get_unchecked((slot_info & SLOT_IDX_MASK) as usize);
                    (slot.handler)(r, slot.word);
                }
            }
            left -= total;
            if POLL && block.poll_loop_len != 0 && dest == block.taken_pc as u32 && dest != skip_pc && left >= block.poll_loop_len as u64 {
                *poll_hit = Some((dest, block.poll_loop_len));
                r.m.set_pc(dest);
                r.m.set_next_pc((dest + 4) & PC_MASK);
                return budget - left;
            }
            pc = dest;
        }

        r.m.set_pc(pc);
        r.m.set_next_pc((pc + 4) & PC_MASK);
        budget - left
    }

    #[cold]
    #[inline(never)]
    fn run_partial(&self, r: &mut Rsp<Lent<'_>>, block: &RspBlock, idx: usize, pc: u32, rem: u64) {
        let pure_len = block.pure_len() as u64;
        if rem <= pure_len {
            let end = idx + rem as usize;
            for i in idx..end {
                // SAFETY: `idx + rem <= idx + pure_len <= WORDS`.
                unsafe {
                    let e = self.entries.get_unchecked(i);
                    (e.handler)(r, e.word);
                }
            }
            let next_pc = (pc + 4 * rem as u32) & PC_MASK;
            r.m.set_pc(next_pc);
            r.m.set_next_pc((next_pc + 4) & PC_MASK);
        } else {
            let end = idx + pure_len as usize;
            for i in idx..end {
                // SAFETY: `idx + pure_len <= WORDS`.
                unsafe {
                    let e = self.entries.get_unchecked(i);
                    (e.handler)(r, e.word);
                }
            }
            let dest = eval_branch(r, block);
            r.m.set_pc(((block.slot_info & SLOT_IDX_MASK) as u32) << 2);
            r.m.set_next_pc(dest);
        }
    }

    /// Marks the event-horizon table and superblock cache stale after any IMEM mutation.
    #[inline(always)]
    pub fn invalidate_horizon(&mut self) {
        self.horizon_dirty = true;
        self.imem_gen = self.imem_gen.wrapping_add(1);
        self.block_epoch = self.block_epoch.wrapping_add(1);
        if self.block_epoch == 0 {
            self.block_epoch = 1;
            self.clear_block_epochs();
        }
    }

    #[cold]
    #[inline(never)]
    fn clear_block_epochs(&mut self) {
        for b in self.blocks.iter_mut() {
            b.epoch = 0;
        }
    }

    /// Provable lower bound on consecutive non-event RSP steps from `(pc, next_pc)`.
    #[inline]
    pub fn safe_steps(&mut self, pc: u32, next_pc: u32, imem: &[u8; 4096]) -> u8 {
        if self.horizon_dirty {
            self.recompute_horizon(imem);
        }
        let at = ((pc & PC_MASK) >> 2) as usize;
        let next = ((next_pc & PC_MASK) >> 2) as usize;
        if next == ((at + 1) & (WORDS - 1)) {
            self.horizon[at]
        } else {
            match self.horizon_kind[at] {
                KIND_EVENT => 0,
                KIND_PURE => self.horizon[next].saturating_add(1),
                _ => 1,
            }
        }
    }

    /// Computes exact shortest-path step distances to any event or dynamic jump across IMEM.
    #[cold]
    #[inline(never)]
    fn recompute_horizon(&mut self, imem: &[u8; 4096]) {
        let mut target = [0u16; WORDS];
        for idx in 0..WORDS {
            let word = u32::from_be(raw_at(imem, idx << 2));
            let (kind, dest) = classify_horizon(word, idx);
            self.horizon_kind[idx] = kind;
            target[idx] = dest;
            self.horizon[idx] = if kind == KIND_EVENT { 0 } else { HORIZON_MAX };
        }
        let mut changed = true;
        while changed {
            changed = false;
            for idx in (0..WORDS).rev() {
                let kind = self.horizon_kind[idx];
                if kind == KIND_EVENT {
                    continue;
                }
                let slot = (idx + 1) & (WORDS - 1);
                let slot_kind = self.horizon_kind[slot];
                let bound = match kind {
                    KIND_PURE => self.horizon[slot].saturating_add(1),
                    KIND_DYNAMIC => if slot_kind == KIND_EVENT { 1 } else { 2 },
                    KIND_JUMP => {
                        if slot_kind == KIND_EVENT {
                            1
                        } else if slot_kind != KIND_PURE {
                            2
                        } else {
                            self.horizon[target[idx] as usize].saturating_add(2)
                        }
                    }
                    _ => {
                        if slot_kind == KIND_EVENT {
                            1
                        } else if slot_kind != KIND_PURE {
                            2
                        } else {
                            let fall = (idx + 2) & (WORDS - 1);
                            self.horizon[target[idx] as usize].min(self.horizon[fall]).saturating_add(2)
                        }
                    }
                };
                if bound < self.horizon[idx] {
                    self.horizon[idx] = bound;
                    changed = true;
                }
            }
        }
        self.horizon_dirty = false;
    }

    #[cold]
    #[inline(never)]
    fn redecode_entry(&mut self, index: usize, word: u32) -> Entry {
        self.decodes += 1;
        let e = decode(word, self.simd_mode);
        self.entries[index] = e;
        self.invalidate_horizon();
        e
    }

    #[inline(always)]
    fn ensure_entry(&mut self, index: usize, word: u32) -> Entry {
        let e = self.entries[index];
        if e.word == word {
            return e;
        }
        self.decodes += 1;
        let decoded = decode(word, self.simd_mode);
        self.entries[index] = decoded;
        decoded
    }

    #[cold]
    #[inline(never)]
    fn build_block(&mut self, start_idx: usize, imem: &[u8; 4096], epoch: u32) {
        let mut pure_len = 0usize;
        let mut exec_len = 0usize;
        let max_straight = MAX_BLOCK_OPS.min(WORDS - start_idx);
        let mut term = TermKind::Straight;
        let mut total_len = 0u8;
        let mut slot_info = ((start_idx + 1) & (WORDS - 1)) as u16 | SLOT_NOP_BIT;
        let mut taken_pc = 0u16;
        let mut fallthrough_pc = (((start_idx + max_straight) & (WORDS - 1)) << 2) as u16;
        let mut rs_reg = 0u8;
        let mut rt_or_rd = 0u8;
        let mut poll_loop_len = 0u8;

        while pure_len < max_straight {
            let idx = start_idx + pure_len;
            let word = u32::from_be(raw_at(imem, idx << 2));
            let e = self.ensure_entry(idx, word);
            if e.info & EVENT != 0 {
                term = TermKind::ToEvent;
                total_len = pure_len as u8;
                fallthrough_pc = (idx << 2) as u16;
                break;
            }
            if e.info & BRANCH != 0 {
                let b_idx = idx;
                let s_idx = (b_idx + 1) & (WORDS - 1);
                let slot_word = u32::from_be(raw_at(imem, s_idx << 2));
                let slot_e = self.ensure_entry(s_idx, slot_word);
                if pure_len + 2 <= MAX_BLOCK_OPS && pure(slot_e.info) {
                    let (b_term, b_taken, b_rs, b_rt_or_rd) = decode_branch(word, b_idx);
                    term = b_term;
                    total_len = (pure_len + 2) as u8;
                    slot_info = (s_idx as u16) | if slot_e.info & NOP_OP != 0 { SLOT_NOP_BIT } else { 0 };
                    taken_pc = b_taken;
                    fallthrough_pc = (((b_idx + 2) & (WORDS - 1)) << 2) as u16;
                    rs_reg = b_rs;
                    rt_or_rd = b_rt_or_rd;
                    poll_loop_len = classify_poll_loop(imem, word, b_idx, s_idx, b_term, b_taken).unwrap_or(0);
                } else if pure_len > 0 {
                    term = TermKind::Straight;
                    total_len = pure_len as u8;
                    fallthrough_pc = (b_idx << 2) as u16;
                } else {
                    let (b_term, b_taken, _, _) = decode_branch(word, b_idx);
                    term = TermKind::StepOne;
                    total_len = 1;
                    slot_info = (s_idx as u16) | SLOT_NOP_BIT;
                    taken_pc = b_taken;
                    fallthrough_pc = (((b_idx + 2) & (WORDS - 1)) << 2) as u16;
                    poll_loop_len = classify_poll_loop(imem, word, b_idx, s_idx, b_term, b_taken).unwrap_or(0);
                }
                break;
            }
            pure_len += 1;
            if e.info & NOP_OP == 0 {
                exec_len = pure_len;
            }
        }
        if term == TermKind::Straight && total_len == 0 {
            total_len = pure_len as u8;
            fallthrough_pc = (((start_idx + pure_len) & (WORDS - 1)) << 2) as u16;
        }

        self.blocks[start_idx] = RspBlock {
            epoch,
            taken_pc,
            fallthrough_pc,
            slot_info,
            rs: rs_reg,
            rt_or_rd,
            exec_len: exec_len as u8,
            total_len,
            term,
            poll_loop_len,
        };
    }
}

/// Evaluates a block's branch/jump terminator inline, applying any link write, and returns target PC.
#[inline(always)]
fn eval_branch(r: &mut Rsp<Lent<'_>>, b: &RspBlock) -> u32 {
    let taken = b.taken_pc as u32;
    let fall = b.fallthrough_pc as u32;
    match b.term {
        TermKind::Jump => taken,
        TermKind::Jal => {
            r.m.p.gpr[31] = fall;
            taken
        }
        TermKind::Jr => r.m.p.gpr[(b.rs & 31) as usize] & PC_MASK,
        TermKind::Jalr => {
            let jump = r.m.p.gpr[(b.rs & 31) as usize] & PC_MASK;
            if b.rt_or_rd != 0 {
                r.m.p.gpr[(b.rt_or_rd & 31) as usize] = fall;
            }
            jump
        }
        TermKind::Beq => {
            if r.m.p.gpr[(b.rs & 31) as usize] == r.m.p.gpr[(b.rt_or_rd & 31) as usize] { taken } else { fall }
        }
        TermKind::Bne => {
            if r.m.p.gpr[(b.rs & 31) as usize] != r.m.p.gpr[(b.rt_or_rd & 31) as usize] { taken } else { fall }
        }
        TermKind::Blez => {
            if (r.m.p.gpr[(b.rs & 31) as usize] as i32) <= 0 { taken } else { fall }
        }
        TermKind::Bgtz => {
            if (r.m.p.gpr[(b.rs & 31) as usize] as i32) > 0 { taken } else { fall }
        }
        TermKind::Bltz => {
            if (r.m.p.gpr[(b.rs & 31) as usize] as i32) < 0 { taken } else { fall }
        }
        TermKind::Bgez => {
            if (r.m.p.gpr[(b.rs & 31) as usize] as i32) >= 0 { taken } else { fall }
        }
        TermKind::Bltzal => {
            let v = r.m.p.gpr[(b.rs & 31) as usize] as i32;
            r.m.p.gpr[31] = fall;
            if v < 0 { taken } else { fall }
        }
        TermKind::Bgezal => {
            let v = r.m.p.gpr[(b.rs & 31) as usize] as i32;
            r.m.p.gpr[31] = fall;
            if v >= 0 { taken } else { fall }
        }
        _ => unreachable!(),
    }
}

/// Decodes a branch/jump word into its `TermKind`, static target PC, and register indices.
fn decode_branch(i: u32, b_idx: usize) -> (TermKind, u16, u8, u8) {
    let op = i >> 26;
    let s = rs(i) as u8;
    let t = rt(i) as u8;
    let d = rd(i) as u8;
    let rel_target = (((b_idx + 1) as u32).wrapping_add(i as i16 as i32 as u32) << 2) & PC_MASK;
    match op {
        0x00 => match i & 0x3F {
            0x08 => (TermKind::Jr, 0, s, 0),
            0x09 => (TermKind::Jalr, 0, s, d),
            _ => unreachable!(),
        },
        0x01 => {
            let term = match (t & 0x10 != 0, t & 1 != 0) {
                (false, false) => TermKind::Bltz,
                (false, true) => TermKind::Bgez,
                (true, false) => TermKind::Bltzal,
                (true, true) => TermKind::Bgezal,
            };
            (term, rel_target as u16, s, 0)
        }
        0x02 => (TermKind::Jump, ((i << 2) & PC_MASK) as u16, 0, 0),
        0x03 => (TermKind::Jal, ((i << 2) & PC_MASK) as u16, 0, 31),
        0x04 => {
            if s == t {
                (TermKind::Jump, rel_target as u16, s, t)
            } else {
                (TermKind::Beq, rel_target as u16, s, t)
            }
        }
        0x05 => {
            if s == t {
                let fall = (((b_idx + 2) & (WORDS - 1)) << 2) as u16;
                (TermKind::Jump, fall, s, t)
            } else {
                (TermKind::Bne, rel_target as u16, s, t)
            }
        }
        0x06 => (TermKind::Blez, rel_target as u16, s, 0),
        0x07 => (TermKind::Bgtz, rel_target as u16, s, 0),
        _ => unreachable!(),
    }
}

/// True when `i` is strictly read-only/idempotent for RSP spin-poll loop skipping.
pub fn is_poll_safe(i: u32) -> bool {
    let op = i >> 26;
    match op {
        0x00 => matches!(
            i & 0x3F,
            0x00 | 0x02 | 0x03 | 0x04 | 0x06 | 0x07
                | 0x20 | 0x21 | 0x22 | 0x23 | 0x24 | 0x25 | 0x26 | 0x27 | 0x2A | 0x2B
        ),
        0x01 => (rt(i) & 0x10) == 0,
        0x02 | 0x04..=0x07 => true,
        0x08..=0x0F => true,
        0x10 => {
            let sub = (i >> 21) & 0x1F;
            let reg = ((i >> 11) & 0x1F) & 0x0F;
            sub == 0x00 && matches!(reg, 0..=6 | 8..=11 | 13..=15)
        }
        0x20 | 0x21 | 0x23 | 0x24 | 0x25 | 0x27 => true,
        _ => false,
    }
}

/// Classifies whether a backward-branch loop `[target_pc..=delay_slot]` is `<= 8` insns and poll-safe.
fn classify_poll_loop(
    imem: &[u8; 4096],
    branch_word: u32,
    b_idx: usize,
    s_idx: usize,
    term: TermKind,
    taken_pc: u16,
) -> Option<u8> {
    match term {
        TermKind::Jump
        | TermKind::Beq
        | TermKind::Bne
        | TermKind::Blez
        | TermKind::Bgtz
        | TermKind::Bltz
        | TermKind::Bgez => {}
        _ => return None,
    }
    if !is_poll_safe(branch_word) {
        return None;
    }
    if (branch_word >> 26) == 0x05 && rs(branch_word) == rt(branch_word) {
        return None;
    }
    let target_idx = (taken_pc >> 2) as usize;
    if target_idx > b_idx {
        return None;
    }
    let len = (b_idx - target_idx) + 2;
    if len > POLL_LOOP_MAX as usize {
        return None;
    }
    for idx in target_idx..b_idx {
        let w = u32::from_be(raw_at(imem, idx << 2));
        if branches(w) || !is_poll_safe(w) {
            return None;
        }
    }
    let slot_word = u32::from_be(raw_at(imem, s_idx << 2));
    if branches(slot_word) || !is_poll_safe(slot_word) {
        return None;
    }
    Some(len as u8)
}

/// Decodes one big-endian IMEM word into an `Entry`.
fn decode(word: u32, simd: bool) -> Entry {
    let h = handler(word, simd);
    let mut info = if Rsp::<Lent<'_>>::is_event(word) {
        EVENT
    } else if branches(word) {
        BRANCH
    } else {
        0
    };
    if info == 0 && (h as usize == (nothing as Handler) as usize) {
        info |= NOP_OP;
    }
    Entry { handler: h, word, info }
}

/// A branch or a jump: the kinds that read or move the program counter.
fn branches(i: u32) -> bool {
    let op = i >> 26;
    (1..=7).contains(&op) || (op == 0 && matches!(i & 0x3F, 0x08 | 0x09))
}

/// Classifies an IMEM instruction for event-horizon propagation and computes any static target word index.
fn classify_horizon(i: u32, idx: usize) -> (u8, u16) {
    if Rsp::<Lent<'_>>::is_event(i) {
        return (KIND_EVENT, 0);
    }
    let op = i >> 26;
    match op {
        0x00 if matches!(i & 0x3F, 0x08 | 0x09) => (KIND_DYNAMIC, 0),
        0x02 | 0x03 => (KIND_JUMP, (i & 0x3FF) as u16),
        0x04 if rs(i) == rt(i) => {
            let dest = ((idx + 1) as u32).wrapping_add(i as i16 as i32 as u32) & 0x3FF;
            (KIND_JUMP, dest as u16)
        }
        0x05 if rs(i) == rt(i) => (KIND_JUMP, ((idx + 2) & 0x3FF) as u16),
        0x01 | 0x04..=0x07 => {
            let dest = ((idx + 1) as u32).wrapping_add(i as i16 as i32 as u32) & 0x3FF;
            (KIND_BRANCH, dest as u16)
        }
        _ => (KIND_PURE, 0),
    }
}

/// Chooses the direct leaf handler for `i`, collapsing pure writes to `r0` to `nothing`.
fn handler(i: u32, simd: bool) -> Handler {
    let (op, function) = (i >> 26, (i & 0x3F) as usize);
    let (target, destination) = (rt(i), rd(i));
    match op {
        0x00 => match function {
            0x08 | 0x09 => SPECIAL[function],
            0x0D => nothing,
            _ if destination == 0 => nothing,
            0x00 => op_sll,
            0x02 => op_srl,
            0x03 => op_sra,
            0x04 | 0x06 | 0x07 | 0x2A | 0x2B => SPECIAL[function],
            0x20 | 0x21 => op_addu,
            0x22 | 0x23 => op_subu,
            0x24 => op_and,
            0x25 => op_or,
            0x26 => op_xor,
            0x27 => op_nor,
            _ => nothing,
        },
        0x01 => regimm,
        0x08..=0x0F if target == 0 => nothing,
        0x08 | 0x09 => op_addiu,
        0x0C => op_andi,
        0x0D => op_ori,
        0x0E => op_xori,
        0x0F => op_lui,
        0x10 => nothing,
        0x12 if i & VECTOR_OPERATION != 0 => vector(i, simd),
        0x12 if matches!(rs(i), 0x00 | 0x02) && target == 0 => nothing,
        0x12 => cop2,
        0x20 | 0x21 | 0x23 | 0x24 | 0x25 | 0x27 if target == 0 => nothing,
        0x20 => op_lb,
        0x21 => op_lh,
        0x23 | 0x27 => op_lw,
        0x24 => op_lbu,
        0x25 => op_lhu,
        0x28 => op_sb,
        0x29 => op_sh,
        0x2B => op_sw,
        #[cfg(target_arch = "x86_64")]
        0x32 if simd => load_simd,
        0x32 => load_vec_scalar,
        #[cfg(target_arch = "x86_64")]
        0x3A if simd => store_simd,
        0x3A => store_vec_scalar,
        0x02..=0x07 | 0x0A | 0x0B => MAIN[op as usize],
        _ => nothing,
    }
}

#[cfg(target_arch = "x86_64")]
fn vector(i: u32, simd: bool) -> Handler {
    if !simd {
        return cop2;
    }
    let function = (i & 0x3F) as usize;
    if (i >> 21) & 0xF <= 1 { VECTOR_WHOLE[function] } else { VECTOR_SHUFFLED[function] }
}

#[cfg(not(target_arch = "x86_64"))]
fn vector(_: u32, _: bool) -> Handler {
    cop2
}

fn nothing(_: &mut Rsp<Lent<'_>>, _: u32) {}

fn main<const OP: u32>(r: &mut Rsp<Lent<'_>>, i: u32) {
    r.main::<OP>(i)
}

fn special<const F: u32>(r: &mut Rsp<Lent<'_>>, i: u32) {
    r.special_function::<F>(i)
}

fn regimm(r: &mut Rsp<Lent<'_>>, i: u32) {
    r.regimm(i)
}

fn cop2(r: &mut Rsp<Lent<'_>>, i: u32) {
    r.cop2(i)
}

fn load_vec_scalar(r: &mut Rsp<Lent<'_>>, i: u32) {
    r.vector_load(i)
}

fn store_vec_scalar(r: &mut Rsp<Lent<'_>>, i: u32) {
    r.vector_store(i)
}

fn op_sll(r: &mut Rsp<Lent<'_>>, i: u32) {
    r.m.p.gpr[rd(i)] = r.m.p.gpr[rt(i)] << ((i >> 6) & 0x1F);
}

fn op_srl(r: &mut Rsp<Lent<'_>>, i: u32) {
    r.m.p.gpr[rd(i)] = r.m.p.gpr[rt(i)] >> ((i >> 6) & 0x1F);
}

fn op_sra(r: &mut Rsp<Lent<'_>>, i: u32) {
    r.m.p.gpr[rd(i)] = ((r.m.p.gpr[rt(i)] as i32) >> ((i >> 6) & 0x1F)) as u32;
}

fn op_addu(r: &mut Rsp<Lent<'_>>, i: u32) {
    r.m.p.gpr[rd(i)] = r.m.p.gpr[rs(i)].wrapping_add(r.m.p.gpr[rt(i)]);
}

fn op_subu(r: &mut Rsp<Lent<'_>>, i: u32) {
    r.m.p.gpr[rd(i)] = r.m.p.gpr[rs(i)].wrapping_sub(r.m.p.gpr[rt(i)]);
}

fn op_and(r: &mut Rsp<Lent<'_>>, i: u32) {
    r.m.p.gpr[rd(i)] = r.m.p.gpr[rs(i)] & r.m.p.gpr[rt(i)];
}

fn op_or(r: &mut Rsp<Lent<'_>>, i: u32) {
    r.m.p.gpr[rd(i)] = r.m.p.gpr[rs(i)] | r.m.p.gpr[rt(i)];
}

fn op_xor(r: &mut Rsp<Lent<'_>>, i: u32) {
    r.m.p.gpr[rd(i)] = r.m.p.gpr[rs(i)] ^ r.m.p.gpr[rt(i)];
}

fn op_nor(r: &mut Rsp<Lent<'_>>, i: u32) {
    r.m.p.gpr[rd(i)] = !(r.m.p.gpr[rs(i)] | r.m.p.gpr[rt(i)]);
}

fn op_addiu(r: &mut Rsp<Lent<'_>>, i: u32) {
    r.m.p.gpr[rt(i)] = r.m.p.gpr[rs(i)].wrapping_add(i as i16 as i32 as u32);
}

fn op_andi(r: &mut Rsp<Lent<'_>>, i: u32) {
    r.m.p.gpr[rt(i)] = r.m.p.gpr[rs(i)] & (i & 0xFFFF);
}

fn op_ori(r: &mut Rsp<Lent<'_>>, i: u32) {
    r.m.p.gpr[rt(i)] = r.m.p.gpr[rs(i)] | (i & 0xFFFF);
}

fn op_xori(r: &mut Rsp<Lent<'_>>, i: u32) {
    r.m.p.gpr[rt(i)] = r.m.p.gpr[rs(i)] ^ (i & 0xFFFF);
}

fn op_lui(r: &mut Rsp<Lent<'_>>, i: u32) {
    r.m.p.gpr[rt(i)] = i << 16;
}

#[inline(always)]
fn dmem_addr(r: &Rsp<Lent<'_>>, i: u32) -> usize {
    (r.m.p.gpr[rs(i)].wrapping_add(i as i16 as i32 as u32) & 0xFFF) as usize
}

#[inline(always)]
fn dmem_u16(d: &[u8; 4096], addr: usize) -> u16 {
    if addr < 0xFFF { u16::from_be_bytes([d[addr], d[addr + 1]]) } else { u16::from_be_bytes([d[0xFFF], d[0]]) }
}

fn op_lb(r: &mut Rsp<Lent<'_>>, i: u32) {
    let addr = dmem_addr(r, i);
    r.m.p.gpr[rt(i)] = r.m.dmem[addr] as i8 as i32 as u32;
}

fn op_lbu(r: &mut Rsp<Lent<'_>>, i: u32) {
    let addr = dmem_addr(r, i);
    r.m.p.gpr[rt(i)] = r.m.dmem[addr] as u32;
}

fn op_lh(r: &mut Rsp<Lent<'_>>, i: u32) {
    let addr = dmem_addr(r, i);
    r.m.p.gpr[rt(i)] = dmem_u16(r.m.dmem, addr) as i16 as i32 as u32;
}

fn op_lhu(r: &mut Rsp<Lent<'_>>, i: u32) {
    let addr = dmem_addr(r, i);
    r.m.p.gpr[rt(i)] = dmem_u16(r.m.dmem, addr) as u32;
}

fn op_lw(r: &mut Rsp<Lent<'_>>, i: u32) {
    let addr = dmem_addr(r, i);
    let d = &*r.m.dmem;
    let v = if addr <= 0xFFC {
        u32::from_be_bytes([d[addr], d[addr + 1], d[addr + 2], d[addr + 3]])
    } else {
        u32::from_be_bytes([d[addr], d[(addr + 1) & 0xFFF], d[(addr + 2) & 0xFFF], d[(addr + 3) & 0xFFF]])
    };
    r.m.p.gpr[rt(i)] = v;
}

fn op_sb(r: &mut Rsp<Lent<'_>>, i: u32) {
    let addr = dmem_addr(r, i);
    r.m.dmem[addr] = r.m.p.gpr[rt(i)] as u8;
}

fn op_sh(r: &mut Rsp<Lent<'_>>, i: u32) {
    let addr = dmem_addr(r, i);
    let bytes = (r.m.p.gpr[rt(i)] as u16).to_be_bytes();
    let d = &mut *r.m.dmem;
    if addr < 0xFFF {
        d[addr] = bytes[0];
        d[addr + 1] = bytes[1];
    } else {
        d[0xFFF] = bytes[0];
        d[0] = bytes[1];
    }
}

fn op_sw(r: &mut Rsp<Lent<'_>>, i: u32) {
    let addr = dmem_addr(r, i);
    let bytes = r.m.p.gpr[rt(i)].to_be_bytes();
    let d = &mut *r.m.dmem;
    if addr <= 0xFFC {
        d[addr..addr + 4].copy_from_slice(&bytes);
    } else {
        d[addr] = bytes[0];
        d[(addr + 1) & 0xFFF] = bytes[1];
        d[(addr + 2) & 0xFFF] = bytes[2];
        d[(addr + 3) & 0xFFF] = bytes[3];
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2,ssse3,sse4.1")]
fn vector_whole<const F: u32>(r: &mut Rsp<Lent<'_>>, i: u32) {
    r.vector_lanes::<F, WHOLE>(i)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2,ssse3,sse4.1")]
fn vector_shuffled<const F: u32>(r: &mut Rsp<Lent<'_>>, i: u32) {
    r.vector_lanes::<F, SHUFFLED>(i)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2,ssse3,sse4.1")]
fn load_simd(r: &mut Rsp<Lent<'_>>, i: u32) {
    r.vector_load_simd(i)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2,ssse3,sse4.1")]
fn store_simd(r: &mut Rsp<Lent<'_>>, i: u32) {
    r.vector_store_simd(i)
}

macro_rules! table {
    ($f:ident; $($n:literal)*) => {
        [$($f::<$n> as Handler,)*]
    };
}

static MAIN: [Handler; 64] = sixty_four!(table!(main));
static SPECIAL: [Handler; 64] = sixty_four!(table!(special));
#[cfg(target_arch = "x86_64")]
static VECTOR_WHOLE: [Handler; 64] = sixty_four!(table!(vector_whole));
#[cfg(target_arch = "x86_64")]
static VECTOR_SHUFFLED: [Handler; 64] = sixty_four!(table!(vector_shuffled));
