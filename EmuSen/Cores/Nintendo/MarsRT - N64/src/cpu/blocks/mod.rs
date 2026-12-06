//! The recompiler: blocks of the VR4300's code validated against memory on entry and run between the interpreter's checks.
//! C#'s `Cpu.Blocks.cs` and `Cpu/Blocks/`; see Mars_Recompiler.md and Mars_Native.md §5.8.

pub mod cache;
pub mod decoded;
pub mod jit;
pub mod ops;
pub mod shape;
pub mod verify;

use crate::cpu::Cpu;
use crate::cpu::cop0::ENTRY_HI;
use crate::cpu::interp::{KERNEL_DIRECT_BASE, KERNEL_DIRECT_SIZE};
use crate::cpu::segments::{self, Mode, Segment};
use crate::cpu::tlb::TlbResult;
use crate::face::{Cycle, Face, round_end};
use crate::memory::bus::{MemoryBus, RDRAM_PAGES};
use crate::memory::dp_threads::site;
use crate::memory::ram::Ram;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use cache::Cache;
use decoded::Op;
use emusen_jit::verify::Reference;
use shape::MAX_WORDS;
use verify::Shadow;

/// How far the recompiler goes: each tier runs everything the one before could not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    /// Step 1: every block a loop over its decoded instructions.
    Decoded,
    /// Step 2: hot blocks compiled by Cranelift, the guest registers in memory.
    Compiled,
    /// Step 3: the registers held in host registers across a block, RDRAM's stores made inline; measured and not the
    /// default, since it costs a third more code and compiling for nothing (§5.8.8).
    Cached,
}

impl Tier {
    /// The tier a caller gets by asking for none: the furthest that measured better than the one before it (§5.8.8).
    pub const BEST: Tier = Tier::Compiled;

    /// 1 is step 1 and so on; 0, or a number past the last, is `BEST`.
    pub fn from_number(n: u32) -> Tier {
        match n {
            1 => Tier::Decoded,
            2 => Tier::Compiled,
            3 => Tier::Cached,
            _ => Tier::BEST,
        }
    }

    fn from_env() -> Tier {
        match std::env::var("EMUSEN_MARSRT_TIER").as_deref() {
            Ok("decoded") | Ok("1") => Tier::Decoded,
            Ok("compiled") | Ok("2") => Tier::Compiled,
            Ok("cached") | Ok("3") => Tier::Cached,
            _ => Tier::BEST,
        }
    }

    /// How a block is compiled at this tier, for a signal processor halted or running beside it.
    fn options(self, verify: bool, beside: bool, cu1_fr: Option<bool>) -> jit::Options {
        jit::Options { cached: self >= Tier::Cached, verify, inline_stores: self >= Tier::Compiled, beside, cu1_fr }
    }
}

/// Entries a block runs before it is handed to the compiler (Mars_Recompiler.md §7's sweep chose 64 for C#).
pub const THRESHOLD: u32 = 64;

/// Bytes of compiled code past which every block is dropped and compiled again as it runs: `emusen-jit`'s budget.
pub const CODE_BOUND: u64 = 256 << 20;

/// A run of consecutive words, the bytes it was shaped from, and what it runs as.
pub struct Block {
    pub start: u32,
    pub words: u32,
    pub refused: bool,
    pub uses_cop1: bool,
    pub first_page: u16,
    pub last_page: u16,
    pub gen0: u32,
    pub gen1: u32,
    /// The most cycles its instructions tick, stalls included.
    pub max_cycles: i64,
    pub runs: u32,
    /// Where the compiler publishes its code, once the block is queued; and the code, once seen there.
    pub quiet: Compiled,
    /// The same for the variant that steps a running signal processor, compiled for blocks that meet one often.
    pub beside: Compiled,
    pub image: Box<[u8]>,
    pub ops: Box<[Op]>,
}

/// One compiled variant of a block: its entries counted, its slot once queued, its code once published.
#[derive(Default)]
pub struct Compiled {
    pub runs: u32,
    pub cu1_fr: Option<bool>,
    pub slot: Option<Arc<jit::Slot>>,
    pub code: Option<jit::Code>,
}

impl Compiled {
    /// The code, compiling it once the entries reach the threshold; returns whether a prior FR slot was reset.
    fn want(&mut self, words: &[Op], start: u32, threshold: u32, options: jit::Options, synchronous: bool, compiler: &mut jit::Jit) -> (Option<jit::Code>, bool) {
        let mut reset_slot = false;
        if self.slot.is_some() && self.cu1_fr != options.cu1_fr {
            if options.cu1_fr.is_none() {
                return (None, false);
            }
            *self = Compiled::default();
            reset_slot = true;
        }
        if self.code.is_some() {
            return (self.code, reset_slot);
        }
        self.runs = self.runs.saturating_add(1);
        match &self.slot {
            Some(slot) => self.code = jit::published(slot),
            None if self.runs >= threshold => {
                let words: Box<[u32]> = words.iter().map(|op| op.word).collect();
                let slot = compiler.enqueue(words, start, options);
                if synchronous {
                    slot.wait();
                    self.code = jit::published(&slot);
                }
                self.cu1_fr = options.cu1_fr;
                self.slot = Some(slot);
            }
            None => {}
        }
        (self.code, reset_slot)
    }
}

impl Block {
    #[inline(always)]
    pub fn end(&self) -> u32 {
        self.start + self.words * 4
    }

    /// Fast entry check: true when neither covered 4 KiB physical page was written since last validation.
    #[inline(always)]
    fn gen_matches(&self, bus: &MemoryBus) -> bool {
        bus.page_gen_at(self.first_page as usize) == self.gen0 && bus.page_gen_at(self.last_page as usize) == self.gen1
    }

    /// Refreshes stored page generations after confirming code bytes still match RDRAM.
    #[inline(always)]
    fn refresh_gen(&mut self, bus: &MemoryBus) {
        self.gen0 = bus.page_gen_at(self.first_page as usize);
        self.gen1 = bus.page_gen_at(self.last_page as usize);
    }

    /// The comparison on entry: the words in memory are the words the block was made from (Mars_Recompiler.md §2.3).
    #[inline(always)]
    fn matches(&self, rdram: &Ram) -> bool {
        rdram[self.start as usize..self.end() as usize] == self.image[..]
    }

    fn shaped(bus: &MemoryBus, start: u32, limit: u32) -> Block {
        let word = |n: u32| bus.rdram.be32(start + 4 * n);
        let s = shape::shape(word, limit);
        let ops: Box<[Op]> = (0..s.words).map(|n| Op { word: word(n), run: ops::handler(word(n)) }).collect();
        let end = start + 4 * s.words;
        let first_page = ((start >> 12) as usize) & (RDRAM_PAGES - 1);
        let last_page = (((end - 1) >> 12) as usize) & (RDRAM_PAGES - 1);
        Block {
            start,
            words: s.words,
            refused: s.refused,
            uses_cop1: ops.iter().any(|op| shape::is_cop1(op.word)),
            first_page: first_page as u16,
            last_page: last_page as u16,
            gen0: bus.page_gen_at(first_page),
            gen1: bus.page_gen_at(last_page),
            max_cycles: ops.iter().map(|op| shape::cycles(op.word)).sum(),
            runs: 0,
            quiet: Compiled::default(),
            beside: Compiled::default(),
            image: bus.rdram[start as usize..end as usize].into(),
            ops,
        }
    }
}

/// What the recompiler did, for the harness and the page.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    /// Blocks shaped, and those shaped again because the words under them changed.
    pub shaped: u64,
    pub discarded: u64,
    /// Dispatches that ran a block, and the instructions they ran.
    pub entries: u64,
    pub instructions: u64,
    /// Dispatches left to one interpreter step: a delay slot, another mode, a refused or page-crossing block, code outside RDRAM.
    pub stepped: u64,
    /// Entries through the TLB.
    pub mapped: u64,
    /// Entries that ran compiled code, and the instructions that code completed.
    pub compiled_entries: u64,
    pub compiled_instructions: u64,
    /// Compiled entries beside a running signal processor, and entries with code that ran decoded, the stop within reach.
    pub compiled_beside: u64,
    pub refused_near_stop: u64,
}

/// The last page a mapped fetch was translated through, trusted while the translation's generation stands (Mars_Recompiler.md §17).
#[derive(Clone, Copy, Default)]
struct Fetch {
    generation: u32,
    page: u64,
    mask: u32,
    frame: u32,
    valid: bool,
}

const FETCH_CACHE_SIZE: usize = 64;
const FETCH_CACHE_MASK: usize = FETCH_CACHE_SIZE - 1;

/// How many values `Blocks::counters` gives.
pub const COUNTERS: usize = 13;

fn empty_jump_cache() -> Box<[jit::ChainEntry; jit::JUMP_CACHE_SIZE]> {
    vec![jit::ChainEntry::EMPTY; jit::JUMP_CACHE_SIZE].into_boxed_slice().try_into().unwrap_or_else(|_| unreachable!())
}

/// The recompiler's state beside a machine: none of it in the save state, all of it rebuilt from memory on demand.
pub struct Blocks {
    pub on: bool,
    pub tier: Tier,
    /// Blocks reached through the TLB; off only to measure them.
    pub mapped: bool,
    /// The interpreter run beside the blocks and compared after every instruction; on in debug builds with `EMUSEN_MARSRT_VERIFY_BLOCKS=1`.
    pub verify: bool,
    cache: Cache,
    fetch: Fetch,
    fetch_pages: Box<[Fetch; FETCH_CACHE_SIZE]>,
    jump_cache: Box<[jit::ChainEntry; jit::JUMP_CACHE_SIZE]>,
    shadow: Option<Box<Shadow>>,
    pub stats: Stats,
    /// Entries before a block is compiled, and whether the dispatcher waits for its code, as the tests need.
    pub threshold: u32,
    pub synchronous: bool,
    /// Compile a variant for a block entered while the signal processor runs; measured and not kept (Mars_Native.md §5.8).
    pub beside_variant: bool,
    /// The compiler, its code's bound (`CODE_BOUND`), and the times the bound dropped every block.
    pub jit: jit::Jit,
}

impl Default for Blocks {
    fn default() -> Self {
        Blocks {
            on: false,
            tier: Tier::from_env(),
            mapped: std::env::var("EMUSEN_MARSRT_NOMAPPEDBLOCKS").map_or(true, |v| v != "1"),
            verify: Blocks::verify_by_default(),
            cache: Cache::default(),
            fetch: Fetch::default(),
            fetch_pages: Box::new([Fetch::default(); FETCH_CACHE_SIZE]),
            jump_cache: empty_jump_cache(),
            shadow: None,
            stats: Stats::default(),
            threshold: std::env::var("EMUSEN_MARSRT_THRESHOLD").ok().and_then(|v| v.parse().ok()).unwrap_or(THRESHOLD),
            synchronous: false,
            beside_variant: std::env::var("EMUSEN_MARSRT_BESIDE").is_ok_and(|v| v == "1"),
            jit: jit::jit(CODE_BOUND),
        }
    }
}

/// A copy of a machine starts with no blocks, and blocks are shaped again from its memory; the settings go with it.
impl Clone for Blocks {
    fn clone(&self) -> Self {
        Blocks {
            on: self.on,
            tier: self.tier,
            mapped: self.mapped,
            verify: self.verify,
            threshold: self.threshold,
            synchronous: self.synchronous,
            beside_variant: self.beside_variant,
            jit: self.jit.clone(),
            ..Blocks::default()
        }
    }
}

impl std::fmt::Debug for Blocks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Blocks {{ on: {}, tier: {:?}, live: {} }}", self.on, self.tier, self.cache.live)
    }
}

impl Blocks {
    /// The verifier's default: `EMUSEN_MARSRT_VERIFY_BLOCKS=1`.
    pub fn verify_by_default() -> bool {
        std::env::var("EMUSEN_MARSRT_VERIFY_BLOCKS").is_ok_and(|v| v == "1")
    }

    /// Live blocks, shaped, discarded, entries, instructions in blocks, interpreter steps, mapped entries, and six the
    /// compiled tiers fill: blocks compiled, nanoseconds compiling, bytes of code, entries and instructions that ran compiled,
    /// and blocks Cranelift refused, which run decoded.
    pub fn counters(&self) -> [i64; COUNTERS] {
        let s = &self.stats;
        let (compiled, nanos, bytes, failed) = self.jit.counters().map_or((0, 0, 0, 0), |c| {
            (c.compiled.load(Relaxed), c.nanos.load(Relaxed), c.bytes.load(Relaxed), c.failed.load(Relaxed))
        });
        [
            self.cache.live as i64,
            s.shaped as i64,
            s.discarded as i64,
            s.entries as i64,
            s.instructions as i64,
            s.stepped as i64,
            s.mapped as i64,
            compiled as i64,
            nanos as i64,
            bytes as i64,
            s.compiled_entries as i64,
            s.compiled_instructions as i64,
            failed as i64,
        ]
    }

    /// Drops cached mapped fetch translations and jump-cache targets without discarding compiled blocks.
    pub fn invalidate_fetch(&mut self) {
        self.fetch.valid = false;
        self.fetch_pages.fill(Fetch::default());
        self.jump_cache.fill(jit::ChainEntry::EMPTY);
    }

    /// Every block forgotten, as a machine of another RDRAM size needs.
    pub fn clear(&mut self) {
        self.cache.clear();
        self.invalidate_fetch();
    }

    /// Drops every block, jump-cache target, and JIT code page.
    pub fn reset(&mut self) {
        self.clear();
        self.jit.reset();
    }

    /// The tier and the verifier set; code compiled under others is dropped with its blocks, which are shaped again.
    pub fn configure(&mut self, tier: Tier, verify: bool) {
        if tier != self.tier || verify != self.verify {
            self.reset();
        }
        self.tier = tier;
        self.verify = verify;
    }

    #[cfg(test)]
    pub(crate) fn jump_cache_populated(&self) -> usize {
        self.jump_cache.iter().filter(|e| !e.code.is_null()).count()
    }

    pub fn live(&self) -> usize {
        self.cache.live
    }

    /// Kernel mode's view of a mapped program counter, returning `(physical, page_mask)` through the cached page when valid.
    fn mapped(&mut self, cpu: &Cpu, pc: u64) -> Option<(u32, u32)> {
        if !self.mapped || cpu.wide_addressing() {
            return None;
        }
        let tlb_gen = cpu.run.tlb_generation;
        let f = self.fetch;
        if f.valid && ((pc ^ f.page) & !(f.mask as u64)) == 0 && f.generation == tlb_gen {
            return Some((f.frame | (pc as u32 & f.mask), f.mask));
        }
        let slot = ((pc >> 12) as usize) & FETCH_CACHE_MASK;
        let cached = self.fetch_pages[slot];
        if cached.valid && ((pc ^ cached.page) & !(cached.mask as u64)) == 0 && cached.generation == tlb_gen {
            self.fetch = cached;
            return Some((cached.frame | (pc as u32 & cached.mask), cached.mask));
        }
        if segments::decode(pc, Mode::Kernel, false) != Segment::Mapped {
            return None;
        }
        let (TlbResult::Mapped(physical), mask) = cpu.tlb.try_translate_sized(pc, cpu.cop0[ENTRY_HI], false) else { return None };
        let entry = Fetch { generation: tlb_gen, page: pc & !(mask as u64), mask, frame: physical & !mask, valid: true };
        self.fetch = entry;
        self.fetch_pages[slot] = entry;
        Some((physical, mask))
    }

    /// One block where one can run, or one interpreter step where none can (Mars_Recompiler.md §3.1).
    pub fn step(&mut self, cpu: &mut Cpu, bus: &mut MemoryBus, cap_at: i64, fields: i64, idle_skip: bool) {
        self.step_in::<Cycle>(cpu, bus, cap_at, fields, idle_skip);
    }

    /// Face-parameterized block dispatch: 1-cycle safe_steps on `Cycle`, 64-cycle rounds on `Byte`.
    pub fn step_in<F: Face>(&mut self, cpu: &mut Cpu, bus: &mut MemoryBus, cap_at: i64, fields: i64, idle_skip: bool) {
        let pc = cpu.pc;
        if cpu.branch_pending || cpu.run.mode != Mode::Kernel || pc & 3 != 0 || cpu.extra_cycles != 0 {
            return self.interpret_in::<F>(cpu, bus);
        }
        let direct = pc.wrapping_sub(KERNEL_DIRECT_BASE) < KERNEL_DIRECT_SIZE;
        let (physical, page_mask) = if direct {
            ((pc as u32) & 0x1FFF_FFFF, 0)
        } else {
            match self.mapped(cpu, pc) {
                Some(found) => found,
                None => return self.interpret_in::<F>(cpu, bus),
            }
        };
        let size = bus.rdram.len() as u32;
        if physical >= size {
            return self.interpret_in::<F>(cpu, bus);
        }
        if cpu.soft_tlb.rdram_len() != size {
            cpu.soft_tlb.set_rdram_len(size);
        }

        // A mapped block keeps to its TLB page, since the next virtual page may be any frame (Mars_Recompiler.md §17).
        let page_bytes = page_mask + 1;
        let limit = if direct { (size - physical) / 4 } else { (page_bytes - (physical & page_mask)).min(size - physical) / 4 };
        let reach = limit.min(MAX_WORDS) * 4;
        let wait_reach = reach.max(self.cache.get(physical).map_or(0, |b| b.words * 4));
        if bus.dp.read_marked(physical) || bus.dp.read_marked(physical + wait_reach - 1) {
            bus.dp.wait_read_range(physical, wait_reach, site::BLOCK);
        }

        let tier = self.tier;
        let verify = self.verify;
        let (threshold, synchronous, beside_variant) = (self.threshold, self.synchronous, self.beside_variant);
        let Blocks { cache, stats, shadow, jit: compiler, jump_cache, .. } = self;
        let block = match cache.get_mut(physical) {
            Some(b) if b.gen_matches(bus) => {
                debug_assert!(b.matches(&bus.rdram), "page_gen missed RDRAM mutation at {:08X}..{:08X}", b.start, b.end());
                b
            }
            Some(b) if b.matches(&bus.rdram) => {
                b.refresh_gen(bus);
                b
            }
            found => {
                if found.is_some() {
                    stats.discarded += 1;
                    jump_cache[jit::jump_cache_index(pc)] = jit::ChainEntry::EMPTY;
                }
                stats.shaped += 1;
                cache.place(Block::shaped(bus, physical, limit))
            }
        };
        if block.refused || (!direct && (physical & page_mask) + block.words * 4 > page_bytes) {
            return self.interpret_in::<F>(cpu, bus);
        }
        block.runs = block.runs.saturating_add(1);

        // The step's own opening: the address, the slot flag, and the interrupt check, whose raise is entered as the step enters it.
        cpu.current_pc = pc;
        cpu.in_delay_slot = false;
        let asserted = bus.mi.asserted();
        if (cpu.run.recheck || asserted != cpu.run.asserted_seen) && cpu.check_interrupts(asserted).is_err() {
            cpu.enter_exception();
            bus.tick_in::<F>(1);
            if let Some(s) = shadow.as_deref_mut() {
                s.follow((cpu, bus), "an interrupt at a block's entry");
            }
            return;
        }

        stats.entries += 1;
        stats.mapped += !direct as u64;
        let before = cpu.instructions;

        if tier >= Tier::Compiled {
            let stop = (*bus.next_event).min(cpu.run.timer_due).min(cap_at);
            let halted = bus.sp.processor.halted;
            let (variant, beside, defer_sp, effective_stop) = if F::BYTE {
                let byte_stop = if halted || (*bus.sp.poll_latched && !verify) {
                    stop
                } else {
                    stop.min(round_end(*bus.sp_synced_cycle))
                };
                (&mut block.quiet, false, false, byte_stop)
            } else if halted {
                (&mut block.quiet, false, false, stop)
            } else if beside_variant {
                (&mut block.beside, true, false, stop)
            } else {
                let safe = if bus.sp.decoded.on && !bus.sp.single_step && bus.sp.trace.is_none() {
                    bus.sp.decoded.safe_steps(bus.sp.processor.pc, bus.sp.processor.next_pc, &bus.sp_imem) as i64
                } else {
                    0
                };
                if safe < block.max_cycles {
                    decoded::run_in::<F>(cpu, bus, block, pc, cap_at, fields, shadow.as_deref_mut());
                    stats.instructions += (cpu.instructions - before) as u64;
                    return;
                }
                (&mut block.quiet, false, true, stop.min(bus.cycles.saturating_add(safe + 1)))
            };
            let cu1_fr = if block.uses_cop1 { cpu.cu1_fr() } else { None };
            let (code, reset_slot) = variant.want(&block.ops, block.start, threshold, tier.options(verify, beside, cu1_fr), synchronous, compiler);
            if reset_slot {
                jump_cache.fill(jit::ChainEntry::EMPTY);
            }
            if let Some(code) = code {
                if !verify && !beside && block.first_page == block.last_page {
                    jump_cache[jit::jump_cache_index(pc)] = jit::ChainEntry {
                        code: code.as_ptr(),
                        target_pc: pc,
                        tlb_gen: cpu.run.tlb_generation as u64,
                        page: block.first_page as u32,
                        page_gen: block.gen0,
                        max_cycles: block.max_cycles,
                    };
                }
                if bus.cycles + block.max_cycles < effective_stop {
                    if defer_sp {
                        *bus.sp_synced_cycle = bus.cycles;
                        *bus.sp_deferred = true;
                    }
                    let block_shadow = if defer_sp { None } else { shadow.as_deref_mut() };
                    let idle_at = if idle_skip { cpu.run.idle_at } else { u64::MAX };
                    let stepped = compiled_in::<F>(cpu, bus, code, pc, effective_stop, jump_cache.as_ptr(), idle_at, block_shadow);
                    if defer_sp
                        && let Some(s) = shadow.as_deref_mut()
                    {
                        for _ in 0..stepped {
                            s.reference.step();
                            s.steps += 1;
                        }
                        s.check((cpu, bus), "a compiled block with deferred RSP");
                    }
                    stats.compiled_entries += 1;
                    stats.compiled_beside += (!halted) as u64;
                    let ran = (cpu.instructions - before) as u64;
                    stats.compiled_instructions += ran;
                    stats.instructions += ran;
                    return;
                }
                stats.refused_near_stop += 1;
            }
        }
        decoded::run_in::<F>(cpu, bus, block, pc, cap_at, fields, shadow.as_deref_mut());
        stats.instructions += (cpu.instructions - before) as u64;
    }

    /// Waits for every block queued to be compiled; for tests that count what compiled code did.
    pub fn settle_compiler(&self) {
        self.jit.drain();
    }

    #[inline(always)]
    fn interpret_in<F: Face>(&mut self, cpu: &mut Cpu, bus: &mut MemoryBus) {
        self.stats.stepped += 1;
        cpu.step_in::<F, false>(bus);
        if let Some(s) = self.shadow.as_deref_mut() {
            s.follow((cpu, bus), "an interpreter step");
        }
    }

    /// The frame's loop, `RunQuietly` with the idle skip, through the blocks; with the verifier on, an interpreter beside it.
    pub fn run_frame(&mut self, cpu: &mut Cpu, bus: &mut MemoryBus, cap_at: i64, idle_skip: bool, rsp_whole: bool) {
        self.run_frame_in::<Cycle>(cpu, bus, cap_at, idle_skip, rsp_whole);
    }

    /// Face-parameterized frame loop through blocks.
    pub fn run_frame_in<F: Face>(&mut self, cpu: &mut Cpu, bus: &mut MemoryBus, cap_at: i64, idle_skip: bool, rsp_whole: bool) {
        let fields = bus.vi.fields;
        self.begin_in::<F>(cpu, bus);
        while bus.vi.fields == fields && bus.cycles < cap_at {
            if idle_skip && cpu.pc == cpu.run.idle_at && cpu.try_idle_in::<F>(bus, cap_at, rsp_whole) {
                if let Some(s) = self.shadow.as_deref_mut() {
                    assert!(s.reference.idle(cap_at, rsp_whole), "the interpreter's machine was not at the idle loop the blocks' was");
                    s.check((cpu, bus), "the idle loop");
                }
                continue;
            }
            self.step_in::<F>(cpu, bus, cap_at, fields, idle_skip);
        }
        self.end(cpu, bus);
    }

    /// Exactly `steps` of the interpreter's steps, a raise counting as one: a block may run only as many cycles as steps remain, and each costs one at least (Mars_Recompiler.md §6).
    pub fn run_steps(&mut self, cpu: &mut Cpu, bus: &mut MemoryBus, steps: u64) {
        self.run_steps_in::<Cycle>(cpu, bus, steps);
    }

    /// Face-parameterized exact-step loop through blocks.
    pub fn run_steps_in<F: Face>(&mut self, cpu: &mut Cpu, bus: &mut MemoryBus, steps: u64) {
        self.begin_in::<F>(cpu, bus);
        let taken = |c: &Cpu| (c.instructions + c.run.exceptions) as u64;
        let end = taken(cpu) + steps;
        while taken(cpu) < end {
            let cap_at = bus.cycles + (end - taken(cpu)) as i64;
            self.step_in::<F>(cpu, bus, cap_at, bus.vi.fields, false);
        }
        self.end(cpu, bus);
    }

    fn begin_in<F: Face>(&mut self, cpu: &Cpu, bus: &MemoryBus) {
        self.shadow = (self.verify && bus.dp.threads.is_none()).then(|| verify::of(cpu, bus, F::KIND));
        // Code is never freed one block at a time; past the bound the compiler's memory goes whole, and every block with it.
        if self.jit.over_budget() {
            self.clear();
        }
    }

    fn end(&mut self, cpu: &Cpu, bus: &MemoryBus) {
        if let Some(s) = self.shadow.take() {
            s.check_all((cpu, bus));
        }
    }
}

struct DeferredSpGuard(*mut MemoryBus);

impl Drop for DeferredSpGuard {
    fn drop(&mut self) {
        // SAFETY: `compiled_in` holds exclusive access to `bus` until the block call returns or unwinds.
        unsafe { (*self.0).sp_flush_deferred() };
    }
}

/// A compiled block's run, and what its exit leaves the dispatcher: the step's tail, as the interpreter would have run it.
#[allow(clippy::too_many_arguments)]
fn compiled_in<F: Face>(
    cpu: &mut Cpu,
    bus: &mut MemoryBus,
    code: jit::Code,
    entry: u64,
    stop: i64,
    jump_cache: *const jit::ChainEntry,
    idle_at: u64,
    shadow: Option<&mut Shadow>,
) -> u64 {
    let before = cpu.instructions;
    let entry_cycles = bus.cycles;
    let marks = &bus.dp.marks;
    let mut x = jit::Context_ {
        entry,
        next_cycles: entry_cycles,
        next_insns: before,
        stop,
        rdram: bus.rdram.as_ptr(),
        rdram_len: bus.rdram.len() as u64,
        read_marks: marks.write_submarks.as_ptr().cast(),
        write_marks: marks.marks.as_ptr().cast(),
        code_write_marks: marks.write_marks.as_ptr().cast(),
        read_tlb: cpu.soft_tlb.read_ptr(),
        write_tlb: cpu.soft_tlb.write_ptr(),
        page_gen: bus.page_gen_ptr(),
        jump_cache,
        idle_at,
        at: 0,
        shadow: shadow.map_or(std::ptr::null_mut(), |s| s as *mut Shadow),
        written: *bus.written,
    };
    let exit = {
        let bus_ptr = bus as *mut MemoryBus;
        let _guard = (!F::BYTE).then(|| DeferredSpGuard(bus_ptr));
        // SAFETY: the code was compiled for the trampoline's host C-ABI block signature and borrows cpu, bus, and x for the call alone.
        unsafe { jit::enter(code, cpu, bus_ptr, &mut x, entry, entry_cycles, before) }
    };
    // SAFETY: the shadow outlives the call, and nothing else holds it.
    let shadow = unsafe { x.shadow.as_mut() };
    match exit {
        jit::DONE => cpu.last_count = bus.count(),
        jit::RAISED => {
            if cpu.instructions != before {
                cpu.last_count = bus.count();
            }
            cpu.enter_exception();
            bus.tick_in::<F>(1);
            if let Some(s) = shadow {
                s.follow((cpu, bus), "a raise in compiled code");
            }
        }
        _ => {
            bus.tick_in::<F>(1 + cpu.extra_cycles as i64);
            cpu.extra_cycles = 0;
            cpu.instructions += 1;
            if bus.cycles >= cpu.run.timer_due {
                cpu.timer_reached(bus);
            }
            cpu.last_count = bus.count();
            if let Some(s) = shadow {
                s.follow((cpu, bus), "an exit after a store or an ender in compiled code");
            }
        }
    }
    (cpu.instructions - before) as u64 + u64::from(exit == jit::RAISED)
}
