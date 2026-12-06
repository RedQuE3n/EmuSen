//! One block as Cranelift IR: the fast path the dispatcher's guard admits, each instruction inline or a call to its handler.
//! See Mars_Native.md §5.8 for what the guard proves and where each field of the step is brought up to date.

use std::mem::offset_of;

use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::ir::types::{F32, F64, I8, I16, I32, I64};
use cranelift_codegen::ir::{self, AbiParam, InstBuilder, MemFlagsData, Value};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Variable};
use cranelift_jit::JITModule;
use cranelift_module::Module;

use super::{CHAIN_MEM, CHAIN_NULLIFIED, CHAIN_PLAIN, Context_, DONE, FINISH, Options, RAISED};
use crate::cpu::Cpu;
use crate::cpu::blocks::ops::{self, Handler};
use crate::cpu::blocks::shape::{self, Class};
use crate::cpu::cop1::{CAUSE_SHIFT, FCSR_CAUSE_UNIMPLEMENTED, FCSR_CONDITION, FCSR_MASKABLE_CAUSES, FLAG_SHIFT, FPU_IMPLEMENTATION};
use crate::cpu::interp::THROUGH_BUS;
use crate::cpu::softfloat as sf;
use crate::memory::bus::MemoryBus;
use crate::memory::dp_threads::SUBPAGES;

const _: () = assert!(cfg!(target_endian = "little"));
const GPR: i32 = offset_of!(Cpu, gpr) as i32;
const FPR: i32 = offset_of!(Cpu, fpr) as i32;
const FCSR: i32 = offset_of!(Cpu, fcsr) as i32;
const HI: i32 = offset_of!(Cpu, hi) as i32;
const LO: i32 = offset_of!(Cpu, lo) as i32;
const PC: i32 = offset_of!(Cpu, pc) as i32;
const NEXT_PC: i32 = offset_of!(Cpu, next_pc) as i32;
const CURRENT_PC: i32 = offset_of!(Cpu, current_pc) as i32;
const BRANCH_PENDING: i32 = offset_of!(Cpu, branch_pending) as i32;
const IN_DELAY_SLOT: i32 = offset_of!(Cpu, in_delay_slot) as i32;
const INSTRUCTIONS: i32 = offset_of!(Cpu, instructions) as i32;
const EXTRA_CYCLES: i32 = offset_of!(Cpu, extra_cycles) as i32;
const IDLE_AT: i32 = offset_of!(Cpu, run.0.idle_at) as i32;
const CYCLES: i32 = offset_of!(MemoryBus, cycles) as i32;
const WRITTEN: i32 = offset_of!(MemoryBus, written.0) as i32;
const HALTED: i32 = offset_of!(MemoryBus, sp.processor.halted) as i32;
const REPEATING: i32 = offset_of!(MemoryBus, mi.repeating) as i32;
const X_ENTRY: i32 = offset_of!(Context_, entry) as i32;
const X_NEXT_CYCLES: i32 = offset_of!(Context_, next_cycles) as i32;
const X_NEXT_INSNS: i32 = offset_of!(Context_, next_insns) as i32;
const X_STOP: i32 = offset_of!(Context_, stop) as i32;
const X_RDRAM: i32 = offset_of!(Context_, rdram) as i32;
const X_LEN: i32 = offset_of!(Context_, rdram_len) as i32;
const X_READ_MARKS: i32 = offset_of!(Context_, read_marks) as i32;
const X_WRITE_MARKS: i32 = offset_of!(Context_, write_marks) as i32;
const X_READ_TLB: i32 = offset_of!(Context_, read_tlb) as i32;
const X_WRITE_TLB: i32 = offset_of!(Context_, write_tlb) as i32;
const X_PAGE_GEN: i32 = offset_of!(Context_, page_gen) as i32;
const X_AT: i32 = offset_of!(Context_, at) as i32;
const X_WRITTEN: i32 = offset_of!(Context_, written) as i32;

const KERNEL_DIRECT_BASE: i64 = 0xFFFF_FFFF_8000_0000u64 as i64;
const PAGE_MASK: i64 = 2047;
const SUBPAGE_MASK: i64 = (SUBPAGES - 1) as i64;

fn trusted() -> MemFlagsData {
    MemFlagsData::trusted()
}


#[inline]
fn rs(i: u32) -> usize {
    ((i >> 21) & 0x1F) as usize
}
#[inline]
fn rt(i: u32) -> usize {
    ((i >> 16) & 0x1F) as usize
}
#[inline]
fn rd(i: u32) -> usize {
    ((i >> 11) & 0x1F) as usize
}
#[inline]
fn ft(i: u32) -> usize {
    ((i >> 16) & 0x1F) as usize
}
#[inline]
fn fs(i: u32) -> usize {
    ((i >> 11) & 0x1F) as usize
}
#[inline]
fn fd(i: u32) -> usize {
    ((i >> 6) & 0x1F) as usize
}
#[inline]
fn fpr_word_off(index: usize, fr: bool) -> i32 {
    if fr {
        FPR + 8 * index as i32
    } else {
        FPR + 8 * (index & !1) as i32 + if index & 1 != 0 { 4 } else { 0 }
    }
}
#[inline]
fn fpr_wide_off(index: usize, fr: bool) -> i32 {
    FPR + 8 * (if fr { index } else { index & !1 }) as i32
}
#[inline]
fn sa(i: u32) -> i64 {
    ((i >> 6) & 0x1F) as i64
}
#[inline]
fn simm(i: u32) -> i64 {
    i as i16 as i64
}
#[inline]
fn imm(i: u32) -> i64 {
    (i & 0xFFFF) as i64
}

fn bit(r: usize) -> u32 {
    if r == 0 { 0 } else { 1 << r }
}

/// The general registers a handler may read and write, for a call-out: the rest stay in host registers across it.
fn effects(i: u32) -> (u32, u32) {
    const ALL: u32 = !1;
    let (s, t, d) = (bit(rs(i)), bit(rt(i)), bit(rd(i)));
    match i >> 26 {
        0x00 => match i & 0x3F {
            0x18..=0x1F => (s | t, 0),
            0x20 | 0x22 | 0x2C | 0x2E => (s | t, d),
            0x30..=0x34 | 0x36 | 0x0C | 0x0D => (s | t, 0),
            _ => (ALL, ALL),
        },
        0x01 => (s, 0),
        0x08 | 0x18 => (s, t),
        0x10 | 0x12 => (t, t),
        0x11 => match rs(i) {
            0x00..=0x02 => (0, t),
            0x04..=0x06 => (t, 0),
            _ => (0, 0),
        },
        0x1A | 0x1B | 0x20..=0x27 | 0x30 | 0x34 | 0x37 => (s | t, t),
        0x28..=0x2E | 0x3F => (s | t, 0),
        0x38 | 0x3C => (s | t, t),
        0x2F | 0x31 | 0x35 | 0x39 | 0x3D => (s, 0),
        _ => (ALL, ALL),
    }
}

/// What the emitter does with a word.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Plan {
    Pure,
    Load { size: u32, signed: bool },
    Store { size: u32 },
    LoadFpu { wide: bool },
    StoreFpu { wide: bool },
    Cop1Pure,
    Cop1SingleArith,
    Cop1Compare { wide: bool },
    MultDiv(i64),
    Call,
    Branch,
    CallBranch,
    Ender,
}

fn plan(i: u32, options: Options) -> Plan {
    let class = shape::class(i);
    if class == Class::Ender {
        return Plan::Ender;
    }
    match i >> 26 {
        0x00 => match i & 0x3F {
            0x00 | 0x02 | 0x03 | 0x04 | 0x06 | 0x07 | 0x0F | 0x10..=0x14 | 0x16 | 0x17 | 0x21 | 0x23..=0x27 | 0x2A | 0x2B | 0x2D | 0x2F | 0x38 | 0x3A
            | 0x3B | 0x3C | 0x3E | 0x3F => Plan::Pure,
            0x08 | 0x09 => Plan::Branch,
            0x18..=0x1F => Plan::MultDiv(shape::cycles(i) - 1),
            _ => Plan::Call,
        },
        0x01 => match rt(i) {
            0x00..=0x03 | 0x10..=0x13 => Plan::Branch,
            _ => Plan::Call,
        },
        0x02..=0x07 | 0x14..=0x17 => Plan::Branch,
        0x09..=0x0F | 0x19 => Plan::Pure,
        0x11 => match options.cu1_fr {
            Some(_) => match rs(i) {
                0x00 | 0x01 | 0x02 | 0x04 | 0x05 => Plan::Cop1Pure,
                0x08 if rt(i) <= 3 => Plan::Branch,
                0x08 => Plan::CallBranch,
                0x10 => match i & 0x3F {
                    0x00..=0x02 => Plan::Cop1SingleArith,
                    0x06 => Plan::Cop1Pure,
                    0x30..=0x3F => Plan::Cop1Compare { wide: false },
                    _ => Plan::Call,
                },
                0x11 => match i & 0x3F {
                    0x06 => Plan::Cop1Pure,
                    0x30..=0x3F => Plan::Cop1Compare { wide: true },
                    _ => Plan::Call,
                },
                _ => Plan::Call,
            },
            None => {
                if rs(i) == 0x08 {
                    Plan::CallBranch
                } else {
                    Plan::Call
                }
            }
        },
        0x20 => Plan::Load { size: 1, signed: true },
        0x21 => Plan::Load { size: 2, signed: true },
        0x23 => Plan::Load { size: 4, signed: true },
        0x24 => Plan::Load { size: 1, signed: false },
        0x25 => Plan::Load { size: 2, signed: false },
        0x27 => Plan::Load { size: 4, signed: false },
        0x31 if options.cu1_fr.is_some() => Plan::LoadFpu { wide: false },
        0x35 if options.cu1_fr.is_some() => Plan::LoadFpu { wide: true },
        0x37 => Plan::Load { size: 8, signed: false },
        0x39 if options.cu1_fr.is_some() => Plan::StoreFpu { wide: false },
        0x3D if options.cu1_fr.is_some() => Plan::StoreFpu { wide: true },
        0x28 if options.inline_stores => Plan::Store { size: 1 },
        0x29 if options.inline_stores => Plan::Store { size: 2 },
        0x2B if options.inline_stores => Plan::Store { size: 4 },
        0x3F if options.inline_stores => Plan::Store { size: 8 },
        0x28..=0x2E | 0x38 | 0x39 | 0x3C | 0x3D | 0x3F => Plan::Store { size: 0 },
        _ => Plan::Call,
    }
}

/// Exact general-purpose register `(reads, writes)` masks accessed inline by one instruction.
fn inline_reg_access(i: u32, options: Options) -> (u32, u32) {
    match plan(i, options) {
        Plan::Pure => match i >> 26 {
            0x00 => match i & 0x3F {
                0x0F => (0, 0),
                0x10 | 0x12 => (0, bit(rd(i))),
                0x11 | 0x13 => (bit(rs(i)), 0),
                0x00 | 0x02 | 0x03 | 0x38 | 0x3A | 0x3B | 0x3C | 0x3E | 0x3F => (bit(rt(i)), bit(rd(i))),
                _ => (bit(rs(i)) | bit(rt(i)), bit(rd(i))),
            },
            0x0F => (0, bit(rt(i))),
            _ => (bit(rs(i)), bit(rt(i))),
        },
        Plan::Load { .. } => (bit(rs(i)), bit(rt(i))),
        Plan::LoadFpu { .. } | Plan::StoreFpu { .. } => (bit(rs(i)), 0),
        Plan::Store { size } if size > 0 => (bit(rs(i)) | bit(rt(i)), 0),
        Plan::Cop1Pure => match rs(i) {
            0x00 | 0x01 | 0x02 => (0, bit(rt(i))),
            0x04 | 0x05 => (bit(rt(i)), 0),
            _ => (0, 0),
        },
        Plan::Branch => match i >> 26 {
            0x00 => (bit(rs(i)), if i & 0x3F == 0x09 { bit(rd(i)) } else { 0 }),
            0x02 => (0, 0),
            0x03 => (0, bit(31)),
            0x11 => (0, 0),
            0x01 => (bit(rs(i)), if rt(i) & 0x10 != 0 { bit(31) } else { 0 }),
            0x04 | 0x05 | 0x14 | 0x15 => (bit(rs(i)) | bit(rt(i)), 0),
            _ => (bit(rs(i)), 0),
        },
        _ => (0, 0),
    }
}

/// How the step's fields stand after an instruction, for the exits and the verifier.
#[derive(Clone, Copy)]
enum After {
    /// A plain instruction outside a slot: the next word is next, nothing pending.
    Plain,
    /// A branch done inline: the slot is next, with `next_pc` as it chose.
    Branch(Value),
    /// The fields are in memory already: a slot, a call-out branch, or a handler that set them.
    Memory,
}

/// The guest registers: in memory (step 2), or in Cranelift variables written back where an observer could look (step 3).
struct Regs {
    cached: bool,
    vars: [Option<Variable>; 32],
    dirty: u32,
}

struct Emitter<'a, 'b> {
    b: &'a mut FunctionBuilder<'b>,
    words: &'a [u32],
    start: u32,
    options: Options,
    cpu: Value,
    bus: Value,
    x: Value,
    entry: Value,
    stop_var: Variable,
    ram: Option<Value>,
    len: Option<Value>,
    read_marks: Option<Value>,
    write_marks: Option<Value>,
    read_tlb: Option<Value>,
    write_tlb: Option<Value>,
    page_gen: Option<Value>,
    c0: Variable,
    i0: Variable,
    consumed: i64,
    done: i64,
    may_break_chain: bool,
    regs: Regs,
    handler: ir::SigRef,
    hook: ir::SigRef,
    step: ir::SigRef,
    ptr: ir::Type,
}

impl Emitter<'_, '_> {
    fn load(&mut self, ty: ir::Type, base: Value, offset: i32) -> Value {
        self.b.ins().load(ty, trusted(), base, offset)
    }

    fn store(&mut self, value: Value, base: Value, offset: i32) {
        self.b.ins().store(trusted(), value, base, offset);
    }

    fn store_imm(&mut self, ty: ir::Type, value: i64, base: Value, offset: i32) {
        let v = self.b.ins().iconst(ty, value);
        self.store(v, base, offset);
    }

    /// The virtual address of the block's `k`th word.
    fn at(&mut self, k: usize) -> Value {
        self.b.ins().iadd_imm_s(self.entry, 4 * k as i64)
    }

    fn gpr(&mut self, r: usize) -> Value {
        if r == 0 {
            return self.b.ins().iconst(I64, 0);
        }
        match self.regs.vars[r] {
            Some(v) if self.regs.cached => self.b.use_var(v),
            _ => {
                let cpu = self.cpu;
                self.load(I64, cpu, GPR + 8 * r as i32)
            }
        }
    }

    fn set_gpr(&mut self, r: usize, value: Value) {
        if r == 0 {
            return;
        }
        match self.regs.vars[r] {
            Some(v) if self.regs.cached => {
                self.b.def_var(v, value);
                self.regs.dirty |= 1 << r;
            }
            _ => {
                let cpu = self.cpu;
                self.store(value, cpu, GPR + 8 * r as i32);
            }
        }
    }

    /// Dirty registers in `mask` written back; with `keep`, they stay dirty on this path, as an exit's copy leaves them.
    fn flush(&mut self, mask: u32, keep: bool) {
        let d = self.regs.dirty & mask;
        for r in 1..32 {
            if d & (1 << r) != 0 {
                let v = self.b.use_var(self.regs.vars[r].unwrap());
                let cpu = self.cpu;
                self.store(v, cpu, GPR + 8 * r as i32);
            }
        }
        if !keep {
            self.regs.dirty &= !mask;
        }
    }

    /// Registers a handler wrote, read back into their variables.
    fn reload(&mut self, mask: u32) {
        if !self.regs.cached {
            return;
        }
        for r in 1..32 {
            if mask & (1 << r) != 0
                && let Some(var) = self.regs.vars[r]
            {
                let cpu = self.cpu;
                let v = self.load(I64, cpu, GPR + 8 * r as i32);
                self.b.def_var(var, v);
                self.regs.dirty &= !(1 << r);
            }
        }
    }

    fn sext32(&mut self, v: Value) -> Value {
        let low = self.b.ins().ireduce(I32, v);
        self.b.ins().sextend(I64, low)
    }

    /// The counters as they stand before the instruction under emission, or after it with `after`.
    fn flush_counters(&mut self, cycles: i64, instructions: i64) {
        let c0 = self.b.use_var(self.c0);
        let c = self.b.ins().iadd_imm_s(c0, cycles);
        let bus = self.bus;
        self.store(c, bus, CYCLES);
        let i0 = self.b.use_var(self.i0);
        let n = self.b.ins().iadd_imm_s(i0, instructions);
        let cpu = self.cpu;
        self.store(n, cpu, INSTRUCTIONS);
    }

    /// The step's fields as they stand after instruction `k`.
    fn fields_after(&mut self, k: usize, after: After) {
        let cpu = self.cpu;
        match after {
            After::Plain => {
                let current = self.at(k);
                self.store(current, cpu, CURRENT_PC);
                let pc = self.at(k + 1);
                self.store(pc, cpu, PC);
                let next = self.at(k + 2);
                self.store(next, cpu, NEXT_PC);
            }
            After::Branch(next) => {
                let current = self.at(k);
                self.store(current, cpu, CURRENT_PC);
                let pc = self.at(k + 1);
                self.store(pc, cpu, PC);
                self.store(next, cpu, NEXT_PC);
                self.store_imm(I8, 1, cpu, BRANCH_PENDING);
            }
            After::Memory => {}
        }
    }

    /// With the verifier on, the interpreter steps once and the two are compared, everything written back first.
    fn verify(&mut self, k: usize, after: After) {
        if !self.options.verify {
            return;
        }
        self.flush_counters(self.consumed, self.done);
        self.fields_after(k, after);
        self.flush(!0, true);
        let f = self.b.ins().iconst(self.ptr, hook as *const () as usize as i64);
        let n = self.b.ins().iconst(I32, k as i64);
        let (cpu, bus, x) = (self.cpu, self.bus, self.x);
        self.b.ins().call_indirect(self.hook, f, &[cpu, bus, x, n]);
        if let After::Branch(_) = after {
            let cpu = self.cpu;
            self.store_imm(I8, 0, cpu, BRANCH_PENDING);
        }
    }

    /// Leaves the block: the counters and every dirty register written back, the exit's instruction named.
    fn exit(&mut self, code: u32, k: usize, cycles: i64, instructions: i64) {
        self.flush_counters(cycles, instructions);
        self.flush(!0, true);
        let x = self.x;
        self.store_imm(I32, k as i64, x, X_AT);
        let c = self.b.ins().iconst(I32, code as i64);
        self.b.ins().return_(&[c]);
    }

    /// Forces this block to exit instead of chaining or looping after a side-effecting cold call.
    fn break_chain(&mut self) {
        self.may_break_chain = true;
        let sentinel = self.b.ins().iconst(I64, i64::MIN);
        self.b.def_var(self.stop_var, sentinel);
    }

    /// Hands off to the native chaining trampoline unless chaining is disabled or broken on this path.
    fn try_chain(&mut self, chain_code: u32, next_pc: Value, k: usize, cycles: i64, instructions: i64, on_miss: impl FnOnce(&mut Self)) {
        if self.options.verify || self.options.beside {
            on_miss(self);
            self.exit(DONE, k, cycles, instructions);
            return;
        }
        if self.may_break_chain {
            let stop = self.b.use_var(self.stop_var);
            let sentinel = self.b.ins().iconst(I64, i64::MIN);
            let ok = self.b.ins().icmp(IntCC::NotEqual, stop, sentinel);
            let chain_blk = self.b.create_block();
            let broken_blk = self.b.create_block();
            self.b.set_cold_block(broken_blk);
            self.b.ins().brif(ok, chain_blk, &[], broken_blk, &[]);

            let dirty = self.regs.dirty;
            self.b.switch_to_block(broken_blk);
            on_miss(self);
            self.exit(DONE, k, cycles, instructions);

            self.b.switch_to_block(chain_blk);
            self.regs.dirty = dirty;
        }
        let c0 = self.b.use_var(self.c0);
        let new_cycles = self.b.ins().iadd_imm_s(c0, cycles);
        let i0 = self.b.use_var(self.i0);
        let new_insns = self.b.ins().iadd_imm_s(i0, instructions);
        self.flush(!0, true);
        let x = self.x;
        self.store(next_pc, x, X_ENTRY);
        self.store(new_cycles, x, X_NEXT_CYCLES);
        self.store(new_insns, x, X_NEXT_INSNS);
        let code = self.b.ins().iconst(I32, chain_code as i64);
        self.b.ins().return_(&[code]);
    }

    /// A cold block for an exit, entered when `condition` holds; emission goes on in the other branch.
    fn exit_if(&mut self, condition: Value, body: impl FnOnce(&mut Self)) {
        let out = self.b.create_block();
        let on = self.b.create_block();
        self.b.set_cold_block(out);
        self.b.ins().brif(condition, out, &[], on, &[]);
        self.b.switch_to_block(out);
        let dirty = self.regs.dirty;
        body(self);
        self.regs.dirty = dirty;
        self.b.switch_to_block(on);
    }

    /// A call to the instruction's own handler; a raise leaves the block, and the handler's answer is returned.
    fn call(&mut self, k: usize, word: u32, slot: bool, sets_pc: bool) -> Value {
        let (reads, writes) = effects(word);
        self.flush_counters(self.consumed, self.done);
        self.flush(reads, false);
        let cpu = self.cpu;
        if !slot {
            let current = self.at(k);
            self.store(current, cpu, CURRENT_PC);
            if sets_pc {
                let pc = self.at(k + 1);
                self.store(pc, cpu, PC);
                let next = self.at(k + 2);
                self.store(next, cpu, NEXT_PC);
            }
        }
        let handler: Handler = ops::handler(word);
        let f = self.b.ins().iconst(self.ptr, handler as usize as i64);
        let w = self.b.ins().iconst(I32, word as i64);
        let bus = self.bus;
        let call = self.b.ins().call_indirect(self.handler, f, &[cpu, bus, w]);
        let answer = self.b.inst_results(call)[0];
        let raised = self.b.ins().icmp_imm_s(IntCC::Equal, answer, ops::RAISED as i64);
        let (consumed, done) = (self.consumed, self.done);
        self.exit_if(raised, |e| e.exit(RAISED, k, consumed, done));
        self.reload(writes);
        if !sets_pc {
            let finish_flag = self.b.ins().band_imm_s(answer, ops::FINISH_BIT as i64);
            let flushed = self.b.ins().icmp_imm_s(IntCC::NotEqual, finish_flag, 0);
            self.exit_if(flushed, |e| {
                if !slot {
                    e.fields_after(k, After::Plain);
                }
                e.exit(FINISH, k, consumed, done);
            });
        }
        answer
    }

    /// The exit after a store that may have rewritten this block's words or reached a device: its tick is the dispatcher's.
    fn landing(&mut self, k: usize, landed: Value, slot: bool) {
        let bus_path = self.b.ins().icmp_imm_s(IntCC::Equal, landed, THROUGH_BUS as i64);
        let low = self.b.ins().iadd_imm_s(landed, 8);
        let above = self.b.ins().icmp_imm_s(IntCC::UnsignedGreaterThan, low, self.start as i64);
        let below = self.b.ins().icmp_imm_s(IntCC::UnsignedLessThan, landed, (self.start + 4 * self.words.len() as u32) as i64);
        let inside = self.b.ins().band(above, below);
        let rewrote = self.b.ins().bor(bus_path, inside);
        let (consumed, done) = (self.consumed, self.done);
        self.exit_if(rewrote, |e| {
            if !slot {
                e.fields_after(k, After::Plain);
            }
            e.exit(FINISH, k, consumed, done);
        });
    }

    fn pure(&mut self, i: u32) {
        let op = i >> 26;
        if op == 0 {
            let f = i & 0x3F;
            let value = match f {
                0x0F => return,
                0x10 => {
                    let cpu = self.cpu;
                    self.load(I64, cpu, HI)
                }
                0x12 => {
                    let cpu = self.cpu;
                    self.load(I64, cpu, LO)
                }
                0x11 | 0x13 => {
                    let v = self.gpr(rs(i));
                    let cpu = self.cpu;
                    self.store(v, cpu, if f == 0x11 { HI } else { LO });
                    return;
                }
                0x00 | 0x02 | 0x03 | 0x38 | 0x3A | 0x3B | 0x3C | 0x3E | 0x3F => {
                    let t = self.gpr(rt(i));
                    let ins = self.b.ins();
                    match f {
                        0x00 => {
                            let r = ins.ishl_imm_s(t, sa(i));
                            self.sext32(r)
                        }
                        0x02 => {
                            let w = ins.ireduce(I32, t);
                            let r = self.b.ins().ushr_imm_s(w, sa(i));
                            self.b.ins().sextend(I64, r)
                        }
                        0x03 => {
                            let r = ins.sshr_imm_s(t, sa(i));
                            self.sext32(r)
                        }
                        0x38 => ins.ishl_imm_s(t, sa(i)),
                        0x3A => ins.ushr_imm_s(t, sa(i)),
                        0x3B => ins.sshr_imm_s(t, sa(i)),
                        0x3C => ins.ishl_imm_s(t, sa(i) + 32),
                        0x3E => ins.ushr_imm_s(t, sa(i) + 32),
                        0x3F => ins.sshr_imm_s(t, sa(i) + 32),
                        _ => unreachable!(),
                    }
                }
                _ => {
                    let t = self.gpr(rt(i));
                    let s = self.gpr(rs(i));
                    let ins = self.b.ins();
                    match f {
                        0x04 => {
                            let n = ins.band_imm_s(s, 0x1F);
                            let r = self.b.ins().ishl(t, n);
                            self.sext32(r)
                        }
                        0x06 => {
                            let n = ins.band_imm_s(s, 0x1F);
                            let w = self.b.ins().ireduce(I32, t);
                            let r = self.b.ins().ushr(w, n);
                            self.b.ins().sextend(I64, r)
                        }
                        0x07 => {
                            let n = ins.band_imm_s(s, 0x1F);
                            let r = self.b.ins().sshr(t, n);
                            self.sext32(r)
                        }
                        0x14 => {
                            let n = ins.band_imm_s(s, 0x3F);
                            self.b.ins().ishl(t, n)
                        }
                        0x16 => {
                            let n = ins.band_imm_s(s, 0x3F);
                            self.b.ins().ushr(t, n)
                        }
                        0x17 => {
                            let n = ins.band_imm_s(s, 0x3F);
                            self.b.ins().sshr(t, n)
                        }
                        0x21 => {
                            let r = ins.iadd(s, t);
                            self.sext32(r)
                        }
                        0x23 => {
                            let r = ins.isub(s, t);
                            self.sext32(r)
                        }
                        0x24 => ins.band(s, t),
                        0x25 => ins.bor(s, t),
                        0x26 => ins.bxor(s, t),
                        0x27 => {
                            let r = ins.bor(s, t);
                            self.b.ins().bnot(r)
                        }
                        0x2A => {
                            let c = ins.icmp(IntCC::SignedLessThan, s, t);
                            self.b.ins().uextend(I64, c)
                        }
                        0x2B => {
                            let c = ins.icmp(IntCC::UnsignedLessThan, s, t);
                            self.b.ins().uextend(I64, c)
                        }
                        0x2D => ins.iadd(s, t),
                        0x2F => ins.isub(s, t),
                        _ => unreachable!("not a pure special function: {f:02X}"),
                    }
                }
            };
            self.set_gpr(rd(i), value);
            return;
        }
        if op == 0x0F {
            let value = self.b.ins().iconst(I64, (imm(i) << 16) as i32 as i64);
            self.set_gpr(rt(i), value);
            return;
        }
        let s = self.gpr(rs(i));
        let ins = self.b.ins();
        let value = match op {
            0x09 => {
                let r = ins.iadd_imm_s(s, simm(i));
                self.sext32(r)
            }
            0x0A => {
                let c = ins.icmp_imm_s(IntCC::SignedLessThan, s, simm(i));
                self.b.ins().uextend(I64, c)
            }
            0x0B => {
                let c = ins.icmp_imm_s(IntCC::UnsignedLessThan, s, simm(i));
                self.b.ins().uextend(I64, c)
            }
            0x0C => ins.band_imm_s(s, imm(i)),
            0x0D => ins.bor_imm_s(s, imm(i)),
            0x0E => ins.bxor_imm_s(s, imm(i)),
            0x19 => ins.iadd_imm_s(s, simm(i)),
            _ => unreachable!("not a pure opcode: {op:02X}"),
        };
        self.set_gpr(rt(i), value);
    }

    fn mark_clear(&mut self, marks: Value, page: Value) -> Value {
        let mark_off = self.b.ins().ishl_imm_s(page, 3);
        let mark_at = self.b.ins().iadd(marks, mark_off);
        let mark = self.load(I64, mark_at, 0);
        self.b.ins().icmp_imm_s(IntCC::Equal, mark, 0)
    }

    fn and_not_repeating(&mut self, ok: Value) -> Value {
        let bus = self.bus;
        let repeating = self.b.ins().uload8(I32, trusted(), bus, REPEATING);
        let quiet = self.b.ins().icmp_imm_s(IntCC::Equal, repeating, 0);
        self.b.ins().band(ok, quiet)
    }

    /// Direct-mapped 32 KiB Soft-TLB and `PageMarks` check for mapped RDRAM accesses.
    fn soft_tlb_lookup(&mut self, address: Value, size: u32, table: Value, marks: Value, is_write: bool) -> (Value, Value) {
        let vpn = self.b.ins().ushr_imm_s(address, 12);
        let mix = self.b.ins().ushr_imm_s(vpn, 4);
        let idx = self.b.ins().bxor(vpn, mix);
        let idx = self.b.ins().band_imm_s(idx, 0xFFF);
        let off = self.b.ins().ishl_imm_s(idx, 3);
        let slot = self.b.ins().iadd(table, off);
        let entry = self.load(I64, slot, 0);
        let addr_mask = !0xFFF_i64 | (size as i64 - 1);
        let expected = self.b.ins().band_imm_s(address, addr_mask);
        let tag = self.b.ins().band_imm_s(entry, !0x7FF_i64);
        let hit = self.b.ins().icmp(IntCC::Equal, tag, expected);
        let page = self.b.ins().band_imm_s(entry, 0x7FF);
        let mark_idx = if is_write {
            page
        } else {
            let sub_base = self.b.ins().ishl_imm_s(page, 4);
            let sub_off = self.b.ins().ushr_imm_s(address, 8);
            let sub_off = self.b.ins().band_imm_s(sub_off, 0xF);
            self.b.ins().bor(sub_base, sub_off)
        };
        let clear = self.mark_clear(marks, mark_idx);
        let ok = self.b.ins().band(hit, clear);
        (page, ok)
    }

    /// Resolves `address` via KSEG0/1 direct check or warm Soft-TLB lookup, branching to `fast(physical)` or `slow`.
    fn resolve_inline(&mut self, address: Value, size: u32, table: Value, marks: Value, is_write: bool, fast: ir::Block, slow: ir::Block) {
        let offset = self.b.ins().iadd_imm_s(address, -KERNEL_DIRECT_BASE);
        let is_direct = self.b.ins().icmp_imm_s(IntCC::UnsignedLessThan, offset, 0x4000_0000);
        let direct_blk = self.b.create_block();
        let mapped_blk = self.b.create_block();
        self.b.ins().brif(is_direct, direct_blk, &[], mapped_blk, &[]);

        self.b.switch_to_block(direct_blk);
        let physical = self.b.ins().band_imm_s(address, 0x1FFF_FFFF);
        let mut ok = self.b.ins().icmp(IntCC::UnsignedLessThan, physical, self.len.unwrap());
        if size > 1 {
            let low = self.b.ins().band_imm_s(address, size as i64 - 1);
            let aligned = self.b.ins().icmp_imm_s(IntCC::Equal, low, 0);
            ok = self.b.ins().band(ok, aligned);
        }
        let mark_idx = if is_write {
            let page = self.b.ins().ushr_imm_s(physical, 12);
            self.b.ins().band_imm_s(page, PAGE_MASK)
        } else {
            let subpage = self.b.ins().ushr_imm_s(physical, 8);
            self.b.ins().band_imm_s(subpage, SUBPAGE_MASK)
        };
        let clear = self.mark_clear(marks, mark_idx);
        ok = self.b.ins().band(ok, clear);
        if is_write {
            ok = self.and_not_repeating(ok);
        }
        self.b.ins().brif(ok, fast, &[ir::BlockArg::Value(physical)], slow, &[]);

        self.b.switch_to_block(mapped_blk);
        let (tlb_page, mut tlb_ok) = self.soft_tlb_lookup(address, size, table, marks, is_write);
        if is_write {
            tlb_ok = self.and_not_repeating(tlb_ok);
        }
        let phys_base = self.b.ins().ishl_imm_s(tlb_page, 12);
        let page_off = self.b.ins().band_imm_s(address, 0xFFF);
        let mapped_phys = self.b.ins().bor(phys_base, page_off);
        self.b.ins().brif(tlb_ok, fast, &[ir::BlockArg::Value(mapped_phys)], slow, &[]);
    }

    fn load_inline(&mut self, k: usize, i: u32, size: u32, signed: bool, fpu: bool, slot: bool) {
        let base = self.gpr(rs(i));
        let address = self.b.ins().iadd_imm_s(base, simm(i));
        let marks = self.read_marks.unwrap();
        let table = self.read_tlb.unwrap();
        let fast = self.b.create_block();
        let physical = self.b.append_block_param(fast, I64);
        let slow = self.b.create_block();
        let joined = self.b.create_block();
        self.b.set_cold_block(slow);
        self.resolve_inline(address, size, table, marks, false, fast, slow);

        let dirty = self.regs.dirty;
        self.b.switch_to_block(fast);
        let at = self.b.ins().iadd(self.ram.unwrap(), physical);
        if fpu {
            let fr = self.options.cu1_fr.unwrap();
            let raw = self.b.ins().load(if size == 8 { I64 } else { I32 }, trusted(), at, 0);
            let value = self.b.ins().bswap(raw);
            let off = if size == 8 { fpr_wide_off(rt(i), fr) } else { fpr_word_off(rt(i), fr) };
            let cpu = self.cpu;
            self.store(value, cpu, off);
        } else {
            // RDRAM is big-endian: a host load, swapped, then extended as the instruction says.
            let value = match size {
                1 if signed => self.b.ins().sload8(I64, trusted(), at, 0),
                1 => self.b.ins().uload8(I64, trusted(), at, 0),
                _ => {
                    let ty = match size {
                        2 => I16,
                        4 => I32,
                        _ => I64,
                    };
                    let raw = self.b.ins().load(ty, trusted(), at, 0);
                    let swapped = self.b.ins().bswap(raw);
                    match (size, signed) {
                        (8, _) => swapped,
                        (_, true) => self.b.ins().sextend(I64, swapped),
                        _ => self.b.ins().uextend(I64, swapped),
                    }
                }
            };
            self.set_gpr(rt(i), value);
        }
        let fast_dirty = self.regs.dirty;
        self.b.ins().jump(joined, &[]);

        self.b.switch_to_block(slow);
        self.regs.dirty = dirty;
        self.call(k, i, slot, false);
        let slow_dirty = self.regs.dirty;
        self.b.ins().jump(joined, &[]);

        self.b.switch_to_block(joined);
        self.regs.dirty = fast_dirty | slow_dirty;
    }

    fn store_inline(&mut self, k: usize, i: u32, size: u32, fpu: bool, slot: bool) {
        let base = self.gpr(rs(i));
        let address = self.b.ins().iadd_imm_s(base, simm(i));
        let marks = self.write_marks.unwrap();
        let table = self.write_tlb.unwrap();
        let fast = self.b.create_block();
        let physical = self.b.append_block_param(fast, I64);
        let slow = self.b.create_block();
        let joined = self.b.create_block();
        let landed = self.b.append_block_param(joined, I64);
        self.b.set_cold_block(slow);
        self.resolve_inline(address, size, table, marks, true, fast, slow);

        let dirty = self.regs.dirty;
        self.b.switch_to_block(fast);
        let at = self.b.ins().iadd(self.ram.unwrap(), physical);
        if fpu {
            let fr = self.options.cu1_fr.unwrap();
            let cpu = self.cpu;
            let off = if size == 8 { fpr_wide_off(rt(i), fr) } else { fpr_word_off(rt(i), fr) };
            let value = self.load(if size == 8 { I64 } else { I32 }, cpu, off);
            let swapped = self.b.ins().bswap(value);
            self.b.ins().store(trusted(), swapped, at, 0);
        } else {
            let value = self.gpr(rt(i));
            if size == 1 {
                self.b.ins().istore8(trusted(), value, at, 0);
            } else {
                let ty = match size {
                    2 => I16,
                    4 => I32,
                    _ => I64,
                };
                let narrow = if size == 8 { value } else { self.b.ins().ireduce(ty, value) };
                let swapped = self.b.ins().bswap(narrow);
                self.b.ins().store(trusted(), swapped, at, 0);
            }
        }
        let page = self.b.ins().ushr_imm_s(physical, 12);
        let page = self.b.ins().band_imm_s(page, PAGE_MASK);
        let gen_off = self.b.ins().ishl_imm_s(page, 2);
        let gen_at = self.b.ins().iadd(self.page_gen.unwrap(), gen_off);
        let stamp = self.load(I32, gen_at, 0);
        let next_gen = self.b.ins().iadd_imm_s(stamp, 1);
        self.store(next_gen, gen_at, 0);
        self.b.ins().jump(joined, &[ir::BlockArg::Value(physical)]);

        self.b.switch_to_block(slow);
        let answer = self.call(k, i, slot, false);
        self.break_chain();
        let reported = self.b.ins().band_imm_s(answer, 0xFFFF_FFFF);
        self.b.ins().jump(joined, &[ir::BlockArg::Value(reported)]);

        self.b.switch_to_block(joined);
        self.regs.dirty = dirty;
        self.landing(k, landed, slot);
    }

    fn finish_with_slow_call(&mut self, k: usize, i: u32, slot: bool, slow: ir::Block, joined: ir::Block) {
        let dirty = self.regs.dirty;
        self.b.switch_to_block(slow);
        self.call(k, i, slot, false);
        self.b.ins().jump(joined, &[]);
        self.b.switch_to_block(joined);
        self.regs.dirty = dirty;
    }

    fn cop1_pure(&mut self, i: u32) {
        let fr = self.options.cu1_fr.unwrap();
        let cpu = self.cpu;
        match rs(i) {
            0x00 => {
                let word = self.load(I32, cpu, fpr_word_off(rd(i), fr));
                let val = self.b.ins().sextend(I64, word);
                self.set_gpr(rt(i), val);
            }
            0x01 => {
                let val = self.load(I64, cpu, fpr_wide_off(rd(i), fr));
                self.set_gpr(rt(i), val);
            }
            0x02 => {
                let val = match rd(i) {
                    0 => self.b.ins().iconst(I64, FPU_IMPLEMENTATION as i32 as i64),
                    31 => {
                        let word = self.load(I32, cpu, FCSR);
                        self.b.ins().sextend(I64, word)
                    }
                    _ => self.b.ins().iconst(I64, 0),
                };
                self.set_gpr(rt(i), val);
            }
            0x04 => {
                let v = self.gpr(rt(i));
                let w = self.b.ins().ireduce(I32, v);
                self.store(w, cpu, fpr_word_off(rd(i), fr));
            }
            0x05 => {
                let v = self.gpr(rt(i));
                self.store(v, cpu, fpr_wide_off(rd(i), fr));
            }
            0x10 | 0x11 => {
                let val = self.load(I64, cpu, fpr_wide_off(fs(i), fr));
                self.store(val, cpu, FPR + 8 * fd(i) as i32);
            }
            _ => unreachable!("not a pure cop1 instruction: {i:08X}"),
        }
    }

    fn cop1_single_arith(&mut self, k: usize, i: u32, slot: bool) {
        let fr = self.options.cu1_fr.unwrap();
        let funct = i & 0x3F;
        let cpu = self.cpu;
        let fcsr = self.load(I32, cpu, FCSR);
        let left = self.load(I32, cpu, fpr_wide_off(fs(i), fr));
        let right = self.load(I32, cpu, FPR + 8 * ft(i) as i32);

        let mode_or_trap = self.b.ins().band_imm_s(fcsr, (0x3 | (sf::INEXACT << 7)) as i64);
        let fast_fcsr = self.b.ins().icmp_imm_s(IntCC::Equal, mode_or_trap, 0);

        let exp_blk = self.b.create_block();
        let normal_blk = self.b.create_block();
        let zero_blk = self.b.create_block();
        let zero_commit = self.b.create_block();
        let compute_blk = self.b.create_block();
        let demote_blk = self.b.create_block();
        let commit_normal_blk = self.b.create_block();
        let slow = self.b.create_block();
        let joined = self.b.create_block();
        self.b.set_cold_block(slow);

        self.b.ins().brif(fast_fcsr, exp_blk, &[], slow, &[]);

        self.b.switch_to_block(exp_blk);
        let left_exp = self.b.ins().ushr_imm_s(left, 23);
        let left_exp = self.b.ins().band_imm_s(left_exp, 0xFF);
        let right_exp = self.b.ins().ushr_imm_s(right, 23);
        let right_exp = self.b.ins().band_imm_s(right_exp, 0xFF);
        let l_m1 = self.b.ins().iadd_imm_s(left_exp, -1);
        let r_m1 = self.b.ins().iadd_imm_s(right_exp, -1);
        let l_norm = self.b.ins().icmp_imm_s(IntCC::UnsignedLessThan, l_m1, 254);
        let r_norm = self.b.ins().icmp_imm_s(IntCC::UnsignedLessThan, r_m1, 254);
        let both_norm = self.b.ins().band(l_norm, r_norm);
        self.b.ins().brif(both_norm, normal_blk, &[], zero_blk, &[]);

        self.b.switch_to_block(zero_blk);
        let l_mag = self.b.ins().band_imm_s(left, 0x7FFF_FFFF);
        let r_mag = self.b.ins().band_imm_s(right, 0x7FFF_FFFF);
        let l_zero = self.b.ins().icmp_imm_s(IntCC::Equal, l_mag, 0);
        let r_zero = self.b.ins().icmp_imm_s(IntCC::Equal, r_mag, 0);
        let l_ok = self.b.ins().bor(l_norm, l_zero);
        let r_ok = self.b.ins().bor(r_norm, r_zero);
        let zero_ok = self.b.ins().band(l_ok, r_ok);
        self.b.ins().brif(zero_ok, zero_commit, &[], slow, &[]);

        self.b.switch_to_block(zero_commit);
        let zero_bits = if funct == 2 {
            let xor = self.b.ins().bxor(left, right);
            self.b.ins().band_imm_s(xor, 0x8000_0000u32 as i32 as i64)
        } else {
            let right_eff = if funct == 1 {
                self.b.ins().bxor_imm_s(right, 0x8000_0000u32 as i32 as i64)
            } else {
                right
            };
            let both_zero = self.b.ins().band(l_zero, r_zero);
            let zz = self.b.ins().band(left, right_eff);
            let one_zero = self.b.ins().select(l_zero, right_eff, left);
            self.b.ins().select(both_zero, zz, one_zero)
        };
        let cleared = self.b.ins().band_imm_s(fcsr, !(FCSR_MASKABLE_CAUSES | FCSR_CAUSE_UNIMPLEMENTED) as i32 as i64);
        self.store(cleared, cpu, FCSR);
        let ext_zero = self.b.ins().uextend(I64, zero_bits);
        self.store(ext_zero, cpu, FPR + 8 * fd(i) as i32);
        self.b.ins().jump(joined, &[]);

        self.b.switch_to_block(normal_blk);
        if funct != 2 {
            let diff = self.b.ins().isub(left_exp, right_exp);
            let shifted = self.b.ins().iadd_imm_s(diff, 28);
            let near = self.b.ins().icmp_imm_s(IntCC::UnsignedLessThanOrEqual, shifted, 56);
            self.b.ins().brif(near, compute_blk, &[], slow, &[]);
        } else {
            self.b.ins().jump(compute_blk, &[]);
        }

        self.b.switch_to_block(compute_blk);
        let a_f32 = self.b.ins().bitcast(F32, MemFlagsData::new(), left);
        let b_f32 = self.b.ins().bitcast(F32, MemFlagsData::new(), right);
        let a = self.b.ins().fpromote(F64, a_f32);
        let b = self.b.ins().fpromote(F64, b_f32);
        let exact = match funct {
            0 => self.b.ins().fadd(a, b),
            1 => self.b.ins().fsub(a, b),
            _ => self.b.ins().fmul(a, b),
        };
        let size = self.b.ins().fabs(exact);
        let min_normal = self.b.ins().f64const(f32::MIN_POSITIVE as f64);
        let ge_min = self.b.ins().fcmp(FloatCC::GreaterThanOrEqual, size, min_normal);
        self.b.ins().brif(ge_min, demote_blk, &[], slow, &[]);

        self.b.switch_to_block(demote_blk);
        let rounded = self.b.ins().fdemote(F32, exact);
        let rounded_bits = self.b.ins().bitcast(I32, MemFlagsData::new(), rounded);
        let rounded_exp = self.b.ins().band_imm_s(rounded_bits, 0x7F80_0000);
        let overflowed = self.b.ins().icmp_imm_s(IntCC::Equal, rounded_exp, 0x7F80_0000);
        self.b.ins().brif(overflowed, slow, &[], commit_normal_blk, &[]);

        self.b.switch_to_block(commit_normal_blk);
        let back = self.b.ins().fpromote(F64, rounded);
        let inexact = self.b.ins().fcmp(FloatCC::NotEqual, back, exact);
        let cleared = self.b.ins().band_imm_s(fcsr, !(FCSR_MASKABLE_CAUSES | FCSR_CAUSE_UNIMPLEMENTED) as i32 as i64);
        let with_inexact = self.b.ins().bor_imm_s(cleared, ((sf::INEXACT << CAUSE_SHIFT) | (sf::INEXACT << FLAG_SHIFT)) as i64);
        let new_fcsr = self.b.ins().select(inexact, with_inexact, cleared);
        self.store(new_fcsr, cpu, FCSR);
        let extended = self.b.ins().uextend(I64, rounded_bits);
        self.store(extended, cpu, FPR + 8 * fd(i) as i32);
        self.b.ins().jump(joined, &[]);
        self.finish_with_slow_call(k, i, slot, slow, joined);
    }

    fn cop1_compare(&mut self, k: usize, i: u32, wide: bool, slot: bool) {
        let fr = self.options.cu1_fr.unwrap();
        let cpu = self.cpu;
        let (ty, fty, exp_mask) = if wide {
            (I64, F64, 0x7FF0_0000_0000_0000u64 as i64)
        } else {
            (I32, F32, 0x7F80_0000u32 as i32 as i64)
        };
        let left = self.load(ty, cpu, fpr_wide_off(fs(i), fr));
        let right = self.load(ty, cpu, FPR + 8 * ft(i) as i32);
        let l_exp = self.b.ins().band_imm_s(left, exp_mask);
        let r_exp = self.b.ins().band_imm_s(right, exp_mask);
        let l_finite = self.b.ins().icmp_imm_s(IntCC::NotEqual, l_exp, exp_mask);
        let r_finite = self.b.ins().icmp_imm_s(IntCC::NotEqual, r_exp, exp_mask);
        let both_finite = self.b.ins().band(l_finite, r_finite);

        let fast = self.b.create_block();
        let slow = self.b.create_block();
        let joined = self.b.create_block();
        self.b.set_cold_block(slow);
        self.b.ins().brif(both_finite, fast, &[], slow, &[]);

        self.b.switch_to_block(fast);
        let fcsr = self.load(I32, cpu, FCSR);
        let cleared = self.b.ins().band_imm_s(fcsr, !(FCSR_MASKABLE_CAUSES | FCSR_CAUSE_UNIMPLEMENTED | FCSR_CONDITION) as i32 as i64);
        let cond = i & 0xF;
        let new_fcsr = match (cond & 4 != 0, cond & 2 != 0) {
            (false, false) => cleared,
            (want_lt, want_eq) => {
                let a = self.b.ins().bitcast(fty, MemFlagsData::new(), left);
                let b = self.b.ins().bitcast(fty, MemFlagsData::new(), right);
                let cc = match (want_lt, want_eq) {
                    (false, true) => FloatCC::Equal,
                    (true, false) => FloatCC::LessThan,
                    (true, true) => FloatCC::LessThanOrEqual,
                    _ => unreachable!(),
                };
                let met = self.b.ins().fcmp(cc, a, b);
                let set_cond = self.b.ins().bor_imm_s(cleared, FCSR_CONDITION as i64);
                self.b.ins().select(met, set_cond, cleared)
            }
        };
        self.store(new_fcsr, cpu, FCSR);
        self.b.ins().jump(joined, &[]);
        self.finish_with_slow_call(k, i, slot, slow, joined);
    }

    /// An inline branch at `k`: returns whether it was taken and the next counter it chose; a likely branch not taken leaves.
    fn branch(&mut self, k: usize, i: u32) -> (Value, Value) {
        let op = i >> 26;
        let cpu = self.cpu;
        let slot_at = self.at(k + 1);
        let after_slot = self.at(k + 2);
        let one = self.b.ins().iconst(I8, 1);
        let (taken, target, likely, link) = match op {
            0x00 => {
                let target = self.gpr(rs(i));
                if i & 0x3F == 0x09 {
                    self.set_gpr(rd(i), after_slot);
                }
                (one, target, false, 0)
            }
            0x02 | 0x03 => {
                let high = self.b.ins().band_imm_s(slot_at, 0xFFFF_FFFF_F000_0000u64 as i64);
                let target = self.b.ins().bor_imm_s(high, ((i & 0x03FF_FFFF) << 2) as i64);
                (one, target, false, if op == 0x03 { 31 } else { 0 })
            }
            0x11 => {
                let fcsr = self.load(I32, cpu, FCSR);
                let cond_bit = self.b.ins().band_imm_s(fcsr, FCSR_CONDITION as i64);
                let selector = rt(i) as u32;
                let cc = if selector & 1 != 0 { IntCC::NotEqual } else { IntCC::Equal };
                let condition = self.b.ins().icmp_imm_s(cc, cond_bit, 0);
                let target = self.b.ins().iadd_imm_s(slot_at, simm(i) << 2);
                (condition, target, selector & 2 != 0, 0)
            }
            _ => {
                let s = self.gpr(rs(i));
                let (condition, likely, link) = if op == 0x01 {
                    let r = rt(i) as u32;
                    let condition = if r & 1 == 0 { IntCC::SignedLessThan } else { IntCC::SignedGreaterThanOrEqual };
                    (self.b.ins().icmp_imm_s(condition, s, 0), r & 2 != 0, if r & 0x10 != 0 { 31 } else { 0 })
                } else {
                    let condition = match op & 3 {
                        0 => {
                            let t = self.gpr(rt(i));
                            self.b.ins().icmp(IntCC::Equal, s, t)
                        }
                        1 => {
                            let t = self.gpr(rt(i));
                            self.b.ins().icmp(IntCC::NotEqual, s, t)
                        }
                        2 => self.b.ins().icmp_imm_s(IntCC::SignedLessThanOrEqual, s, 0),
                        _ => self.b.ins().icmp_imm_s(IntCC::SignedGreaterThan, s, 0),
                    };
                    (condition, op >= 0x14, 0)
                };
                let target = self.b.ins().iadd_imm_s(slot_at, simm(i) << 2);
                (condition, target, likely, link)
            }
        };
        if link != 0 {
            self.set_gpr(link, after_slot);
        }

        // `Branch`: a taken branch to its own address marks where the idle loop may be.
        if op == 0x00 || op == 0x02 || op == 0x03 {
            let current = self.at(k);
            let itself = self.b.ins().icmp(IntCC::Equal, target, current);
            let mark = self.b.create_block();
            let on = self.b.create_block();
            self.b.ins().brif(itself, mark, &[], on, &[]);
            self.b.switch_to_block(mark);
            let current = self.at(k);
            self.store(current, cpu, IDLE_AT);
            self.break_chain();
            self.b.ins().jump(on, &[]);
            self.b.switch_to_block(on);
        } else if simm(i) == -1 {
            let current = self.at(k);
            let mark = self.b.create_block();
            let on = self.b.create_block();
            self.b.ins().brif(taken, mark, &[], on, &[]);
            self.b.switch_to_block(mark);
            self.store(current, cpu, IDLE_AT);
            self.break_chain();
            self.b.ins().jump(on, &[]);
            self.b.switch_to_block(on);
        }

        if likely {
            // Not taken, the slot is thrown away: the counters move past it, nothing pending, and the block ends after the branch's tick.
            let nullified = self.b.create_block();
            let on = self.b.create_block();
            self.b.ins().brif(taken, on, &[], nullified, &[]);
            self.b.switch_to_block(nullified);
            let dirty = self.regs.dirty;
            if !self.options.verify && !self.options.beside {
                let target_pc = self.at(k + 2);
                let (cycles, insns) = (self.consumed + 1, self.done + 1);
                self.try_chain(CHAIN_NULLIFIED, target_pc, k, cycles, insns, |e| {
                    let current = e.at(k);
                    e.store(current, cpu, CURRENT_PC);
                    let pc = e.at(k + 2);
                    e.store(pc, cpu, PC);
                    let next = e.at(k + 3);
                    e.store(next, cpu, NEXT_PC);
                });
            } else {
                let current = self.at(k);
                self.store(current, cpu, CURRENT_PC);
                let pc = self.at(k + 2);
                self.store(pc, cpu, PC);
                let next = self.at(k + 3);
                self.store(next, cpu, NEXT_PC);
                self.tick_and_leave(k, 1, After::Memory);
            }
            self.regs.dirty = dirty;
            self.b.switch_to_block(on);
        }
        let next = self.b.ins().select(taken, target, after_slot);
        (taken, next)
    }

    /// The delay slot's own step: the fields the interpreter sets before it, from where the branch left them.
    fn open_slot(&mut self, k: usize, next: Option<Value>) {
        let cpu = self.cpu;
        let current = self.at(k);
        self.store(current, cpu, CURRENT_PC);
        let next = match next {
            Some(v) => {
                self.store_imm(I8, 1, cpu, IN_DELAY_SLOT);
                v
            }
            None => {
                let pending = self.load(I8, cpu, BRANCH_PENDING);
                self.store(pending, cpu, IN_DELAY_SLOT);
                self.load(I64, cpu, NEXT_PC)
            }
        };
        self.store_imm(I8, 0, cpu, BRANCH_PENDING);
        self.store(next, cpu, PC);
        let after = self.b.ins().iadd_imm_s(next, 4);
        self.store(after, cpu, NEXT_PC);
    }

    /// The signal processor's share of the tick, in the variant that runs beside it: stepped as the tick steps it, and the
    /// block left at once if the step wrote memory or moved the interrupt line, as C#'s `RspRan` leaves.
    fn beside(&mut self, k: usize, cycles: i64, after: After) {
        if !self.options.beside {
            return;
        }
        let bus = self.bus;
        let halted = self.b.ins().uload8(I32, trusted(), bus, HALTED);
        let step = self.b.create_block();
        let on = self.b.create_block();
        self.b.ins().brif(halted, on, &[], step, &[]);
        self.b.switch_to_block(step);
        let c0 = self.b.use_var(self.c0);
        let now = self.b.ins().iadd_imm_s(c0, self.consumed);
        self.store(now, bus, CYCLES);
        let f = self.b.ins().iconst(self.ptr, rsp_tick as *const () as usize as i64);
        let n = self.b.ins().iconst(I32, cycles);
        let (cpu, x) = (self.cpu, self.x);
        let call = self.b.ins().call_indirect(self.step, f, &[cpu, bus, x, n]);
        let changed = self.b.inst_results(call)[0];
        let out = self.b.create_block();
        self.b.ins().brif(changed, out, &[], on, &[]);
        self.b.switch_to_block(out);
        let dirty = self.regs.dirty;
        self.leave(k, cycles, after);
        self.regs.dirty = dirty;
        self.b.switch_to_block(on);
    }

    /// Out after instruction `k` and its tick, at a step boundary: the fields, the counters, the verifier, the registers.
    fn leave(&mut self, k: usize, cycles: i64, after: After) {
        let (consumed, done) = (self.consumed, self.done);
        self.consumed += cycles;
        self.done += 1;
        self.verify(k, after);
        self.fields_after(k, after);
        let (c, d) = (self.consumed, self.done);
        self.exit(DONE, k, c, d);
        self.consumed = consumed;
        self.done = done;
    }

    /// The instruction's tick: the processor beside it if it runs, then the counters and the verifier.
    fn tick(&mut self, k: usize, cycles: i64, after: After) {
        self.beside(k, cycles, after);
        self.consumed += cycles;
        self.done += 1;
        self.verify(k, after);
    }

    /// A tick on a path that leaves right after it.
    fn tick_and_leave(&mut self, k: usize, cycles: i64, after: After) {
        self.beside(k, cycles, after);
        self.leave(k, cycles, after);
    }

    /// One instruction; returns the next counter and taken flag a branch chose, for its slot and the loop-back.
    fn instruction(&mut self, k: usize, slot: bool) -> Option<(Option<Value>, Option<Value>)> {
        let i = self.words[k];
        let after = if slot { After::Memory } else { After::Plain };
        let mut cycles = 1;
        match plan(i, self.options) {
            Plan::Pure => self.pure(i),
            Plan::Load { size, signed } => self.load_inline(k, i, size, signed, false, slot),
            Plan::LoadFpu { wide } => self.load_inline(k, i, if wide { 8 } else { 4 }, false, true, slot),
            Plan::Store { size: 0 } => {
                let answer = self.call(k, i, slot, false);
                self.break_chain();
                let landed = self.b.ins().band_imm_s(answer, 0xFFFF_FFFF);
                self.landing(k, landed, slot);
                if self.options.beside {
                    // A store through the bus into RDRAM counts as a write; it is the block's own, and not the processor's.
                    let (bus, x) = (self.bus, self.x);
                    let written = self.load(I64, bus, WRITTEN);
                    self.store(written, x, X_WRITTEN);
                }
            }
            Plan::Store { size } => self.store_inline(k, i, size, false, slot),
            Plan::StoreFpu { wide } => self.store_inline(k, i, if wide { 8 } else { 4 }, true, slot),
            Plan::Cop1Pure => self.cop1_pure(i),
            Plan::Cop1SingleArith => self.cop1_single_arith(k, i, slot),
            Plan::Cop1Compare { wide } => self.cop1_compare(k, i, wide, slot),
            Plan::MultDiv(stall) => {
                self.call(k, i, slot, false);
                let cpu = self.cpu;
                self.store_imm(I32, 0, cpu, EXTRA_CYCLES);
                cycles += stall;
            }
            Plan::Call => {
                self.call(k, i, slot, false);
            }
            Plan::Ender => {
                self.call(k, i, slot, true);
                let (consumed, done) = (self.consumed, self.done);
                self.exit(FINISH, k, consumed, done);
                return None;
            }
            Plan::Branch => {
                let (taken, next) = self.branch(k, i);
                self.tick(k, 1, After::Branch(next));
                return Some((Some(next), Some(taken)));
            }
            Plan::CallBranch => {
                self.call(k, i, slot, true);
                let cpu = self.cpu;
                let pending = self.load(I8, cpu, BRANCH_PENDING);
                let nullified = self.b.create_block();
                let on = self.b.create_block();
                self.b.ins().brif(pending, on, &[], nullified, &[]);
                self.b.switch_to_block(nullified);
                let dirty = self.regs.dirty;
                self.tick_and_leave(k, 1, After::Memory);
                self.regs.dirty = dirty;
                self.b.switch_to_block(on);
                self.tick(k, 1, After::Memory);
                return Some((None, None));
            }
        }
        self.tick(k, cycles, after);
        Some((None, None))
    }
}

/// The signal processor's step inside a tick, and whether it wrote memory or moved the interrupt line since the block's entry.
unsafe extern "C" fn rsp_tick(cpu: *mut Cpu, bus: *mut MemoryBus, x: *mut Context_, cycles: u32) -> u32 {
    // SAFETY: the compiled block lends the machine and its context for the call.
    let (cpu, bus, x) = unsafe { (&mut *cpu, &mut *bus, &*x) };
    bus.cycles += cycles as i64;
    bus.sp_step(cycles as i64);
    (*bus.written != x.written || bus.mi.asserted() != cpu.run.asserted_seen) as u32
}

/// The verifier's call: the interpreter's step, then the comparison; the count a step leaves is written first.
unsafe extern "C" fn hook(cpu: *mut Cpu, bus: *mut MemoryBus, x: *mut Context_, _k: u32) {
    // SAFETY: the compiled block lends the machine and its context for the call.
    let (cpu, bus, x) = unsafe { (&mut *cpu, &mut *bus, &mut *x) };
    cpu.last_count = bus.count();
    if let Some(shadow) = unsafe { x.shadow.as_mut() } {
        shadow.follow((cpu, bus), "a compiled instruction");
    }
}

/// Emits one block into `func`, which `emusen-jit` has cleared and then declares and defines.
pub fn lower(module: &JITModule, func: &mut ir::Function, functions: &mut FunctionBuilderContext, words: &[u32], start: u32, options: Options) -> Result<(), String> {
    let ptr = module.target_config().pointer_type();
    func.signature.params.extend([
        AbiParam::new(ptr),
        AbiParam::new(ptr),
        AbiParam::new(ptr),
        AbiParam::new(I64),
        AbiParam::new(I64),
        AbiParam::new(I64),
    ]);
    func.signature.returns.push(AbiParam::new(I32));
    let mut handler = module.make_signature();
    handler.params.extend([AbiParam::new(ptr), AbiParam::new(ptr), AbiParam::new(I32)]);
    handler.returns.push(AbiParam::new(I64));
    let mut hook = module.make_signature();
    hook.params.extend([AbiParam::new(ptr), AbiParam::new(ptr), AbiParam::new(ptr), AbiParam::new(I32)]);
    let mut step = hook.clone();
    step.returns.push(AbiParam::new(I32));

    {
        let mut b = FunctionBuilder::new(func, functions);
        let head = b.create_block();
        b.append_block_params_for_function_params(head);
        b.switch_to_block(head);
        let params = b.block_params(head);
        let (cpu, bus, x, entry, cycles, instructions) = (params[0], params[1], params[2], params[3], params[4], params[5]);
        let handler = b.import_signature(handler);
        let hook = b.import_signature(hook);
        let step = b.import_signature(step);
        let mut has_inline_load = false;
        let mut has_inline_store = false;
        for &w in words {
            match plan(w, options) {
                Plan::Load { .. } | Plan::LoadFpu { .. } => has_inline_load = true,
                Plan::Store { size } if size > 0 => has_inline_store = true,
                Plan::StoreFpu { .. } => has_inline_store = true,
                _ => {}
            }
        }
        let stop_var = b.declare_var(I64);
        let stop = b.ins().load(I64, trusted(), x, X_STOP);
        b.def_var(stop_var, stop);
        let ram = (has_inline_load || has_inline_store).then(|| b.ins().load(ptr, trusted(), x, X_RDRAM));
        let len = (has_inline_load || has_inline_store).then(|| b.ins().load(I64, trusted(), x, X_LEN));
        let read_marks = has_inline_load.then(|| b.ins().load(ptr, trusted(), x, X_READ_MARKS));
        let write_marks = has_inline_store.then(|| b.ins().load(ptr, trusted(), x, X_WRITE_MARKS));
        let read_tlb = has_inline_load.then(|| b.ins().load(ptr, trusted(), x, X_READ_TLB));
        let write_tlb = has_inline_store.then(|| b.ins().load(ptr, trusted(), x, X_WRITE_TLB));
        let page_gen = has_inline_store.then(|| b.ins().load(ptr, trusted(), x, X_PAGE_GEN));
        let c0 = b.declare_var(I64);
        let i0 = b.declare_var(I64);
        b.def_var(c0, cycles);
        b.def_var(i0, instructions);

        let loops = loops_back(words, options);
        let mut vars = [None; 32];
        let mut written = 0u32;
        if options.cached {
            let mut live_in = 0u32;
            let mut defined = 0u32;
            let mut exact_reads = 0u32;
            let mut exact_writes = 0u32;
            for &w in words {
                let (r, wr) = inline_reg_access(w, options);
                live_in |= r & !defined;
                exact_reads |= r;
                exact_writes |= wr;
                defined |= wr;
            }
            written = exact_writes;
            let preload = if loops { exact_reads | exact_writes } else { live_in };
            let write_only = (exact_reads | exact_writes) & !preload;
            let zero = (write_only != 0).then(|| b.ins().iconst(I64, 0));
            for r in 1..32 {
                let bit_r = 1u32 << r;
                if preload & bit_r != 0 {
                    let v = b.declare_var(I64);
                    let value = b.ins().load(I64, trusted(), cpu, GPR + 8 * r as i32);
                    b.def_var(v, value);
                    vars[r] = Some(v);
                } else if write_only & bit_r != 0 {
                    let v = b.declare_var(I64);
                    b.def_var(v, zero.unwrap());
                    vars[r] = Some(v);
                }
            }
        }
        let top = b.create_block();
        b.ins().jump(top, &[]);
        b.switch_to_block(top);

        let mut e = Emitter {
            b: &mut b,
            words,
            start,
            options,
            cpu,
            bus,
            x,
            entry,
            stop_var,
            ram,
            len,
            read_marks,
            write_marks,
            read_tlb,
            write_tlb,
            page_gen,
            c0,
            i0,
            consumed: 0,
            done: 0,
            may_break_chain: false,
            regs: Regs { cached: options.cached, vars, dirty: if loops { written } else { 0 } },
            handler,
            hook,
            step,
            ptr,
        };

        let n = words.len();
        let mut k = 0;
        let mut ended = false;
        while k < n {
            match e.instruction(k, false) {
                None => {
                    ended = true;
                    break;
                }
                Some((Some(next), taken)) => {
                    // The slot, then the block's end or its loop back to the head.
                    e.open_slot(k + 1, Some(next));
                    if e.instruction(k + 1, true).is_none() {
                        ended = true;
                        break;
                    }
                    finish_after_slot(&mut e, k + 1, Some(next), loops.then_some(taken).flatten(), top);
                    ended = true;
                    break;
                }
                Some((None, None)) if shape::class(words[k]) == Class::Branch => {
                    e.open_slot(k + 1, None);
                    if e.instruction(k + 1, true).is_none() {
                        ended = true;
                        break;
                    }
                    finish_after_slot(&mut e, k + 1, None, None, top);
                    ended = true;
                    break;
                }
                Some(_) => k += 1,
            }
        }
        if !ended {
            // Ended by the cap or the page: the last word's successor is next.
            let last = n - 1;
            let next_pc = e.at(n);
            let (consumed, done) = (e.consumed, e.done);
            e.try_chain(CHAIN_PLAIN, next_pc, last, consumed, done, |e| e.fields_after(last, After::Plain));
        }
        b.seal_all_blocks();
        b.finalize(module.target_config());
    }

    Ok(())
}

/// Whether the block's branch returns to its own first word, which a pass loops on rather than leaving; the idle loop is the frame loop's.
fn loops_back(words: &[u32], options: Options) -> bool {
    let n = words.len();
    if n < 2 || shape::class(words[n - 2]) != Class::Branch {
        return false;
    }
    let i = words[n - 2];
    let relative = matches!(i >> 26, 0x04..=0x07 | 0x14..=0x17)
        || (i >> 26 == 0x01 && matches!(rt(i), 0x00..=0x03 | 0x10..=0x13))
        || (options.cu1_fr.is_some() && i >> 26 == 0x11 && rs(i) == 0x08 && rt(i) <= 3);
    let idle = n == 2 && i == 0x1000_FFFF && words[1] == 0;
    relative && !idle && simm(i) == -((n - 1) as i64)
}

/// After the slot: back to the head while the guard holds and the branch was taken, else chain or exit at a step boundary.
fn finish_after_slot(e: &mut Emitter, slot: usize, next: Option<Value>, taken: Option<Value>, top: ir::Block) {
    let (consumed, done) = (e.consumed, e.done);
    if let Some(taken) = taken {
        let back = e.b.create_block();
        let out = e.b.create_block();
        e.b.ins().brif(taken, back, &[], out, &[]);

        e.b.switch_to_block(back);
        let c0 = e.b.use_var(e.c0);
        let cycles = e.b.ins().iadd_imm_s(c0, consumed);
        let i0 = e.b.use_var(e.i0);
        let instructions = e.b.ins().iadd_imm_s(i0, done);
        let max: i64 = e.words.iter().map(|&w| shape::cycles(w)).sum();
        let reach = e.b.ins().iadd_imm_s(cycles, max);
        let stop = e.b.use_var(e.stop_var);
        let fits = e.b.ins().icmp(IntCC::SignedLessThan, reach, stop);
        let again = e.b.create_block();
        let stay_out = e.b.create_block();
        e.b.ins().brif(fits, again, &[], stay_out, &[]);

        e.b.switch_to_block(again);
        e.b.def_var(e.c0, cycles);
        e.b.def_var(e.i0, instructions);
        let cpu = e.cpu;
        e.store_imm(I8, 0, cpu, IN_DELAY_SLOT);
        e.b.ins().jump(top, &[]);

        e.b.switch_to_block(stay_out);
        e.exit(DONE, slot, consumed, done);

        e.b.switch_to_block(out);
    }
    let next_pc = next.unwrap_or_else(|| {
        let cpu = e.cpu;
        e.load(I64, cpu, PC)
    });
    e.try_chain(CHAIN_MEM, next_pc, slot, consumed, done, |_| {});
}
