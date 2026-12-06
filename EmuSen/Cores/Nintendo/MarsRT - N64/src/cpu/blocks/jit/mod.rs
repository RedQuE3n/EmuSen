//! Steps 2 and 3 of the recompiler: the VR4300's lowering, the context a compiled block reads and the exits it returns. The
//! thread, publication, module and code budget are `emusen-jit`'s. See Mars_Native.md §5.8 and EmuSen_Jit.md.

mod emit;

use std::mem::offset_of;
use std::sync::LazyLock;

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::types::{I8, I32, I64};
use cranelift_codegen::ir::{self, AbiParam, BlockArg, InstBuilder, MemFlagsData};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{Linkage, Module, default_libcall_names};

use crate::cpu::Cpu;
use crate::memory::bus::MemoryBus;

pub use emusen_jit::Slot;

/// A compiled block's native entry address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Code(*const u8);

// SAFETY: compiled block addresses point to immutable finalized executable memory owned by `Blocks::jit`.
unsafe impl Send for Code {}
unsafe impl Sync for Code {}

impl Code {
    #[inline(always)]
    pub fn as_ptr(self) -> *const u8 {
        self.0
    }
}

/// Direct-mapped jump-cache size for native block chaining.
pub const JUMP_CACHE_BITS: u32 = 12;
pub const JUMP_CACHE_SIZE: usize = 1 << JUMP_CACHE_BITS;
pub const JUMP_CACHE_MASK: usize = JUMP_CACHE_SIZE - 1;

#[inline(always)]
pub fn jump_cache_index(pc: u64) -> usize {
    (((pc >> 2) ^ (pc >> 13)) as usize) & JUMP_CACHE_MASK
}

/// One direct-mapped native chain target validated inline before chaining to the next block.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
pub struct ChainEntry {
    pub code: *const u8,
    pub target_pc: u64,
    pub tlb_gen: u64,
    pub page: u32,
    pub page_gen: u32,
    pub max_cycles: i64,
}

// SAFETY: `code` points to immutable finalized executable memory owned by `Blocks::jit` and cleared on every flush or reset.
unsafe impl Send for ChainEntry {}
unsafe impl Sync for ChainEntry {}

impl ChainEntry {
    pub const EMPTY: ChainEntry = ChainEntry {
        code: std::ptr::null(),
        target_pc: u64::MAX,
        tlb_gen: 0,
        page: 0,
        page_gen: 0,
        max_cycles: 0,
    };
}

const _: () = assert!(std::mem::size_of::<ChainEntry>() == 64);

/// The block ran to its end, or looped back until its guard failed; the machine stands at a step boundary.
pub const DONE: u32 = 0;
/// The instruction `at` raised; the counters and registers are as before it.
pub const RAISED: u32 = 1;
/// The instruction `at` ran and its tick is the dispatcher's, which is the interpreter's own.
pub const FINISH: u32 = 2;
/// Internal trampoline exit codes: chain to `x.entry` with `pc`/`next_pc`/`current_pc` already stored, plain fallthrough, or nullified likely branch.
pub(crate) const CHAIN_MEM: u32 = 3;
pub(crate) const CHAIN_PLAIN: u32 = 4;
pub(crate) const CHAIN_NULLIFIED: u32 = 5;

type TrampolineFn = unsafe extern "C" fn(*const u8, *mut Cpu, *mut MemoryBus, *mut Context_, u64, i64, i64) -> u32;

struct Trampoline {
    _module: JITModule,
    enter: TrampolineFn,
}

// SAFETY: finalized trampoline executable pages are immutable and live for the process lifetime.
unsafe impl Send for Trampoline {}
unsafe impl Sync for Trampoline {}

static TRAMPOLINE: LazyLock<Trampoline> = LazyLock::new(build_trampoline);

fn build_trampoline() -> Trampoline {
    let builder = JITBuilder::with_flags(&[("opt_level", "speed")], default_libcall_names()).expect("a host Cranelift targets");
    let mut module = JITModule::new(builder);
    let ptr = module.target_config().pointer_type();
    let mut ctx = module.make_context();
    let mut fb_ctx = FunctionBuilderContext::new();
    let trusted = MemFlagsData::trusted();

    ctx.func.signature = module.make_signature();
    ctx.func.signature.params.extend([
        AbiParam::new(ptr),
        AbiParam::new(ptr),
        AbiParam::new(ptr),
        AbiParam::new(ptr),
        AbiParam::new(I64),
        AbiParam::new(I64),
        AbiParam::new(I64),
    ]);
    ctx.func.signature.returns.push(AbiParam::new(I32));

    let mut block_sig = module.make_signature();
    block_sig.params.extend([
        AbiParam::new(ptr),
        AbiParam::new(ptr),
        AbiParam::new(ptr),
        AbiParam::new(I64),
        AbiParam::new(I64),
        AbiParam::new(I64),
    ]);
    block_sig.returns.push(AbiParam::new(I32));

    {
        let mut b = FunctionBuilder::new(&mut ctx.func, &mut fb_ctx);
        let head = b.create_block();
        b.append_block_params_for_function_params(head);
        b.switch_to_block(head);
        let p = b.block_params(head);
        let (code0, cpu, bus, x, entry0, cycles0, insns0) = (p[0], p[1], p[2], p[3], p[4], p[5], p[6]);
        let sig = b.import_signature(block_sig);

        let stop = b.ins().load(I64, trusted, x, offset_of!(Context_, stop) as i32);
        let idle_at = b.ins().load(I64, trusted, x, offset_of!(Context_, idle_at) as i32);
        let jump_cache = b.ins().load(ptr, trusted, x, offset_of!(Context_, jump_cache) as i32);
        let page_gen = b.ins().load(ptr, trusted, x, offset_of!(Context_, page_gen) as i32);
        let code_write_marks = b.ins().load(ptr, trusted, x, offset_of!(Context_, code_write_marks) as i32);

        let loop_blk = b.create_block();
        let cur_code = b.append_block_param(loop_blk, ptr);
        let cur_pc = b.append_block_param(loop_blk, I64);
        let cur_cycles = b.append_block_param(loop_blk, I64);
        let cur_insns = b.append_block_param(loop_blk, I64);
        let chain_blk = b.create_block();
        let check_page_blk = b.create_block();
        let hit_blk = b.create_block();
        let miss_blk = b.create_block();
        let store_fields_blk = b.create_block();
        let done_blk = b.create_block();
        let ret_blk = b.create_block();
        let ret_val = b.append_block_param(ret_blk, I32);
        b.set_cold_block(miss_blk);
        b.set_cold_block(ret_blk);

        b.ins().jump(loop_blk, &[BlockArg::Value(code0), BlockArg::Value(entry0), BlockArg::Value(cycles0), BlockArg::Value(insns0)]);

        b.switch_to_block(loop_blk);
        let call = b.ins().call_indirect(sig, cur_code, &[cpu, bus, x, cur_pc, cur_cycles, cur_insns]);
        let exit = b.inst_results(call)[0];
        let is_chain = b.ins().icmp_imm_s(IntCC::UnsignedGreaterThanOrEqual, exit, CHAIN_MEM as i64);
        b.ins().brif(is_chain, chain_blk, &[], ret_blk, &[BlockArg::Value(exit)]);

        b.switch_to_block(ret_blk);
        b.ins().return_(&[ret_val]);

        b.switch_to_block(chain_blk);
        let next_pc = b.ins().load(I64, trusted, x, offset_of!(Context_, entry) as i32);
        let next_cycles = b.ins().load(I64, trusted, x, offset_of!(Context_, next_cycles) as i32);
        let next_insns = b.ins().load(I64, trusted, x, offset_of!(Context_, next_insns) as i32);
        let not_idle = b.ins().icmp(IntCC::NotEqual, next_pc, idle_at);

        let s1 = b.ins().ushr_imm_s(next_pc, 2);
        let s2 = b.ins().ushr_imm_s(next_pc, 13);
        let idx = b.ins().bxor(s1, s2);
        let idx = b.ins().band_imm_s(idx, JUMP_CACHE_MASK as i64);
        let off = b.ins().ishl_imm_s(idx, 6);
        let slot = b.ins().iadd(jump_cache, off);

        let target_pc = b.ins().load(I64, trusted, slot, offset_of!(ChainEntry, target_pc) as i32);
        let next_code = b.ins().load(ptr, trusted, slot, offset_of!(ChainEntry, code) as i32);
        let tlb_gen = b.ins().load(I64, trusted, slot, offset_of!(ChainEntry, tlb_gen) as i32);
        let page = b.ins().uload32(trusted, slot, offset_of!(ChainEntry, page) as i32);
        let entry_page_gen = b.ins().load(I32, trusted, slot, offset_of!(ChainEntry, page_gen) as i32);
        let max_cycles = b.ins().load(I64, trusted, slot, offset_of!(ChainEntry, max_cycles) as i32);

        let pc_ok = b.ins().icmp(IntCC::Equal, target_pc, next_pc);
        let code_ok = b.ins().icmp_imm_s(IntCC::NotEqual, next_code, 0);
        let cpu_tlb_gen = b.ins().uload32(trusted, cpu, offset_of!(Cpu, run.0.tlb_generation) as i32);
        let tlb_ok = b.ins().icmp(IntCC::Equal, tlb_gen, cpu_tlb_gen);
        let reach = b.ins().iadd(next_cycles, max_cycles);
        let budget_ok = b.ins().icmp(IntCC::SignedLessThan, reach, stop);

        let ok0 = b.ins().band(not_idle, pc_ok);
        let ok1 = b.ins().band(code_ok, tlb_ok);
        let ok2 = b.ins().band(ok0, ok1);
        let pre_ok = b.ins().band(ok2, budget_ok);
        b.ins().brif(pre_ok, check_page_blk, &[], miss_blk, &[]);

        b.switch_to_block(check_page_blk);
        let pg_off = b.ins().ishl_imm_s(page, 2);
        let pg_ptr = b.ins().iadd(page_gen, pg_off);
        let cur_page_gen = b.ins().load(I32, trusted, pg_ptr, 0);
        let gen_ok = b.ins().icmp(IntCC::Equal, cur_page_gen, entry_page_gen);
        let cwm_off = b.ins().ishl_imm_s(page, 3);
        let cwm_ptr = b.ins().iadd(code_write_marks, cwm_off);
        let cwm = b.ins().load(I64, trusted, cwm_ptr, 0);
        let cwm_ok = b.ins().icmp_imm_s(IntCC::Equal, cwm, 0);
        let page_ok = b.ins().band(gen_ok, cwm_ok);
        b.ins().brif(page_ok, hit_blk, &[], miss_blk, &[]);

        b.switch_to_block(hit_blk);
        b.ins().store(trusted, next_pc, cpu, offset_of!(Cpu, current_pc) as i32);
        let zero8 = b.ins().iconst(I8, 0);
        b.ins().store(trusted, zero8, cpu, offset_of!(Cpu, in_delay_slot) as i32);
        b.ins().jump(loop_blk, &[BlockArg::Value(next_code), BlockArg::Value(next_pc), BlockArg::Value(next_cycles), BlockArg::Value(next_insns)]);

        b.switch_to_block(miss_blk);
        b.ins().store(trusted, next_cycles, bus, offset_of!(MemoryBus, cycles) as i32);
        b.ins().store(trusted, next_insns, cpu, offset_of!(Cpu, instructions) as i32);
        let is_mem = b.ins().icmp_imm_s(IntCC::Equal, exit, CHAIN_MEM as i64);
        b.ins().brif(is_mem, done_blk, &[], store_fields_blk, &[]);

        b.switch_to_block(store_fields_blk);
        let is_plain = b.ins().icmp_imm_s(IntCC::Equal, exit, CHAIN_PLAIN as i64);
        let minus4 = b.ins().iconst(I64, -4);
        let minus8 = b.ins().iconst(I64, -8);
        let delta = b.ins().select(is_plain, minus4, minus8);
        let cur_pc_out = b.ins().iadd(next_pc, delta);
        let after_pc = b.ins().iadd_imm_s(next_pc, 4);
        b.ins().store(trusted, cur_pc_out, cpu, offset_of!(Cpu, current_pc) as i32);
        b.ins().store(trusted, next_pc, cpu, offset_of!(Cpu, pc) as i32);
        b.ins().store(trusted, after_pc, cpu, offset_of!(Cpu, next_pc) as i32);
        b.ins().jump(done_blk, &[]);

        b.switch_to_block(done_blk);
        let done = b.ins().iconst(I32, DONE as i64);
        b.ins().return_(&[done]);

        b.seal_all_blocks();
        b.finalize(module.target_config());
    }

    let id = module.declare_function("marsrt_chain_enter", Linkage::Local, &ctx.func.signature).expect("trampoline declaration");
    module.define_function(id, &mut ctx).expect("trampoline definition");
    module.finalize_definitions().expect("trampoline finalized");
    let addr = module.get_finalized_function(id);
    // SAFETY: `marsrt_chain_enter` was compiled with the host C calling convention matching `TrampolineFn`.
    let enter = unsafe { std::mem::transmute::<*const u8, TrampolineFn>(addr) };
    Trampoline { _module: module, enter }
}

/// Enters compiled blocks through the process-global native chaining trampoline.
#[inline(always)]
pub unsafe fn enter(code: Code, cpu: *mut Cpu, bus: *mut MemoryBus, x: *mut Context_, entry: u64, cycles: i64, instructions: i64) -> u32 {
    // SAFETY: caller guarantees `code` is a finalized compiled block and lends exclusive `cpu`/`bus`/`x` access.
    unsafe { (TRAMPOLINE.enter)(code.0, cpu, bus, x, entry, cycles, instructions) }
}

/// What a compiled block reads and reports beyond the machine.
#[repr(C)]
pub struct Context_ {
    /// Target virtual PC on chain handoff.
    pub entry: u64,
    /// Cycle counter on chain handoff.
    pub next_cycles: i64,
    /// Instruction counter on chain handoff.
    pub next_insns: i64,
    /// The earliest of the next event, the timer and the caller's cap; the guard kept every instruction short of it.
    pub stop: i64,
    pub rdram: *mut u8,
    pub rdram_len: u64,
    /// `DpInterface`'s 256 B sub-page write marks for inline CPU loads.
    pub read_marks: *const i64,
    /// `DpInterface`'s 4 KiB page marks for inline CPU stores.
    pub write_marks: *const i64,
    /// `DpInterface`'s 4 KiB page write marks for chained code-page checks.
    pub code_write_marks: *const i64,
    /// Direct-mapped 32 KiB Soft-TLB read and write tables.
    pub read_tlb: *const u64,
    pub write_tlb: *const u64,
    /// Per-4 KiB physical RDRAM page write generation stamps bumped by inline stores.
    pub page_gen: *mut u32,
    /// Direct-mapped jump cache for native block chaining.
    pub jump_cache: *const ChainEntry,
    /// `cpu.run.idle_at` when idle skipping is enabled, else `u64::MAX`.
    pub idle_at: u64,
    /// The instruction an exit names.
    pub at: u32,
    /// The verifier's interpreter, or null.
    pub shadow: *mut crate::cpu::blocks::verify::Shadow,
    /// The bus's write count at entry, less the block's own stores, for the variant beside a running signal processor.
    pub written: i64,
}

/// How a block is compiled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// Guest registers held in host registers across the block (step 3).
    pub cached: bool,
    /// A call to the verifier after every instruction.
    pub verify: bool,
    /// Loads and stores of RDRAM made by the code itself (step 3's stores; step 2 inlines the loads).
    pub inline_stores: bool,
    /// The variant for a running signal processor, stepped after every instruction as the tick steps it.
    pub beside: bool,
    /// `None` when COP1 is unusable (or unused by the block); `Some(fr)` when `CU1` is active with `STATUS.FR = fr`.
    pub cu1_fr: Option<bool>,
}

/// The VR4300's lowering, `emit.rs`, for `emusen-jit`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Vr4300;

impl emusen_jit::Lowering for Vr4300 {
    type Options = Options;
    const NAME: &'static str = "marsrt";
    const EXITS: &'static [&'static str] = &["done", "raised", "finish"];

    fn lower(&mut self, module: &JITModule, func: &mut ir::Function, functions: &mut FunctionBuilderContext, words: &[u32], start: u32, options: Options) -> Result<(), String> {
        emit::lower(module, func, functions, words, start, options)
    }
}

/// The dispatcher's compiler: started at the first block that needs it, dropped with the machine or past the code's bound.
pub type Jit = emusen_jit::Jit<Vr4300>;

/// A compiler with the code's bound, writing the perf map with `EMUSEN_MARSRT_PERFMAP=1`.
pub fn jit(code_bound: u64) -> Jit {
    let mut jit = Jit::new(Vr4300, code_bound);
    jit.perf_map = std::env::var("EMUSEN_MARSRT_PERFMAP").is_ok_and(|v| v == "1");
    jit
}

/// A slot's code, once published.
#[inline(always)]
pub fn published(slot: &Slot) -> Option<Code> {
    slot.published().map(Code)
}
