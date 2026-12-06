//! The VR4300 interpreter: the step, the fetch, translation, and the integer instructions. C#'s Cpu.cs and Cpu/Opcodes. See Mars_Cpu.md.

use crate::face::{Cycle, Face, round_end, rsp_ticks_2_3};
use crate::memory::bus::MemoryBus;
use crate::memory::dp_threads::site;
use crate::cpu::cop0::*;
use crate::cpu::{Cpu, Exec, Fault, Raised, code};
use crate::cpu::segments::{self, Mode, Segment};
use crate::cpu::tlb::TlbResult;

/// KSEG0 and KSEG1 as a sign-extended range, where kernel mode never mirrors.
pub const KERNEL_DIRECT_BASE: u64 = 0xFFFF_FFFF_8000_0000;
pub const KERNEL_DIRECT_SIZE: u64 = 0x4000_0000;

pub const MULTIPLY_STALL: i32 = 5;
pub const MULTIPLY_DOUBLE_STALL: i32 = 8;
pub const DIVIDE_STALL: i32 = 37;
pub const DIVIDE_DOUBLE_STALL: i32 = 69;
/// `MultiplyOperandBits`: how wide the multiplier reads its second operand.
const MULTIPLY_OPERAND_BITS: u32 = 35;

#[inline(always)]
pub fn rs(i: u32) -> usize {
    ((i >> 21) & 0x1F) as usize
}
#[inline(always)]
pub fn rt(i: u32) -> usize {
    ((i >> 16) & 0x1F) as usize
}
#[inline(always)]
pub fn rd(i: u32) -> usize {
    ((i >> 11) & 0x1F) as usize
}
#[inline(always)]
pub(crate) fn sa(i: u32) -> u32 {
    (i >> 6) & 0x1F
}
#[inline(always)]
pub(crate) fn immediate(i: u32) -> u64 {
    (i & 0xFFFF) as u64
}
#[inline(always)]
pub(crate) fn signed_immediate(i: u32) -> i64 {
    i as i16 as i64
}

#[inline(always)]
fn overflowed_add(left: i64, right: i64, result: i64) -> bool {
    ((left ^ result) & (right ^ result)) < 0
}

#[inline(always)]
fn overflowed_subtract(left: i64, right: i64, result: i64) -> bool {
    ((left ^ right) & (left ^ result)) < 0
}

/// `IsDoubleword`: what the other two modes may run only with their own addressing bit.
#[inline(always)]
fn is_doubleword(op: u32, instruction: u32) -> bool {
    match op {
        0x00 => matches!(
            instruction & 0x3F,
            0x14 | 0x16 | 0x17 | 0x1C | 0x1D | 0x1E | 0x1F | 0x2C | 0x2D | 0x2E | 0x2F | 0x38 | 0x3A | 0x3B | 0x3C | 0x3E | 0x3F
        ),
        0x18 | 0x19 | 0x1A | 0x1B | 0x2C | 0x2D | 0x34 | 0x37 | 0x3C | 0x3F => true,
        _ => false,
    }
}

impl Cpu {
    /// `new Cpu(bus)`: the program counter at IPL's entry, the mode derived, the timer scheduled.
    pub fn power_on(bus: &MemoryBus) -> Cpu {
        let mut cpu = Cpu { pc: 0xFFFF_FFFF_A400_0040, next_pc: 0xFFFF_FFFF_A400_0044, ..Cpu::default() };
        cpu.soft_tlb.set_rdram_len(bus.rdram.len() as u32);
        cpu.refresh_mode();
        cpu.schedule_timer(bus);
        cpu
    }

    /// `Step`: one instruction, or the exception it raised; the plain step, with no debugger seam in it.
    #[inline(always)]
    pub fn step(&mut self, bus: &mut MemoryBus) {
        self.step_in::<Cycle, false>(bus);
    }

    /// The step the observed frame takes: the same instruction, with the debugger's seams compiled in (Mars_Native.md §6.5).
    #[inline(always)]
    pub fn step_hooked(&mut self, bus: &mut MemoryBus) {
        self.step_in::<Cycle, true>(bus);
    }

    /// Face-parameterized CPU step with optional debugger hooks.
    #[inline(always)]
    pub fn step_in<F: Face, const HOOKED: bool>(&mut self, bus: &mut MemoryBus) {
        self.current_pc = self.pc;
        self.in_delay_slot = self.branch_pending;
        if HOOKED {
            let trace_cpu = self.hooks.trace_mask & 1 != 0;
            let pre = if trace_cpu {
                self.hooks.begin_step_trace();
                let cart_pal = bus.cart.as_ref().is_some_and(|c| c.is_pal);
                let rp = bus.vi.raster_pos(bus.cycles, bus.vi.fields.max(0) as u64, cart_pal);
                let (reg_count, reg_indices, regs) = snapshot_trace_regs(self.hooks.trace_flags, 1, |r| self.gpr[r]);
                Some((bus.cycles as u64, self.pc, rp.scanline, rp.dot, reg_count, reg_indices, regs))
            } else {
                None
            };
            let fetched = match self.step_body::<F, true>(bus) {
                Ok(insn) => Some(insn),
                Err(_) => {
                    let is_irq = self.run.fault.code == code::INTERRUPT;
                    self.enter_exception();
                    if is_irq {
                        self.hooks.step_ctrl_flags |= crate::cpu::hooks::trace_rec::INTERRUPT;
                        if self.hooks.event_categories & crate::cpu::hooks::hw_event::IRQ != 0 {
                            let cart_pal = bus.cart.as_ref().is_some_and(|c| c.is_pal);
                            let rp = bus.vi.raster_pos(bus.cycles, bus.vi.fields.max(0) as u64, cart_pal);
                            self.hooks.push_hw_event(crate::cpu::hooks::hw_event::IRQ, rp.scanline, rp.dot, self.pc as u32, self.cop0[CAUSE] as u32, self.current_pc as u32, 0, 0xFF, 0);
                        }
                    }
                    if self.hooks.cdl_any {
                        self.mark_cdl_target(bus, self.pc, crate::cpu::hooks::cdl::SUB_ENTRY as u8);
                    }
                    bus.tick_in::<F>(1);
                    None
                }
            };
            if let Some((cycle, pc, scanline, dot, reg_count, reg_indices, regs)) = pre {
                let (insn_len, insn_bytes) = match fetched {
                    Some(w) => {
                        let b = w.to_be_bytes();
                        (4u8, [b[0], b[1], b[2], b[3], 0, 0, 0, 0])
                    }
                    None => (0u8, [0u8; 8]),
                };
                let rec = emusen_native::core::TraceRecord {
                    size: std::mem::size_of::<emusen_native::core::TraceRecord>() as u32,
                    flags: self.hooks.step_mem_flags | self.hooks.step_ctrl_flags,
                    cycle,
                    pc,
                    mem_addr: self.hooks.step_mem_addr,
                    mem_value: self.hooks.step_mem_value,
                    scanline,
                    dot,
                    disasm_flags: crate::cpu::hooks::disasm::MIPS64,
                    processor: 0,
                    insn_len,
                    reg_count,
                    mem_space: self.hooks.step_mem_space,
                    insn_bytes,
                    reg_indices,
                    regs,
                };
                self.hooks.trace_log.push_back(rec);
            }
            return;
        }
        if self.step_body::<F, false>(bus).is_err() {
            self.enter_exception();
            bus.tick_in::<F>(1);
        }
    }

    #[inline(always)]
    fn step_body<F: Face, const HOOKED: bool>(&mut self, bus: &mut MemoryBus) -> Exec<u32> {
        let asserted = bus.mi.asserted();
        if self.run.recheck || asserted != self.run.asserted_seen {
            self.check_interrupts(asserted)?;
        }
        let instruction = self.fetch_instruction::<HOOKED>(bus)?;
        self.branch_pending = false;
        self.pc = self.next_pc;
        self.next_pc = self.pc.wrapping_add(4);
        self.execute::<HOOKED>(bus, instruction)?;
        if HOOKED && self.hooks.cdl_any && self.hooks.pending_target_cdl != 0 {
            let bits = self.hooks.pending_target_cdl;
            self.hooks.pending_target_cdl = 0;
            self.mark_cdl_target(bus, self.next_pc, bits);
        }
        let ticks = 1 + self.extra_cycles as i64;
        if HOOKED {
            self.tick_bus_hooked::<F>(bus, ticks);
        } else {
            bus.tick_in::<F>(ticks);
        }
        self.extra_cycles = 0;
        self.instructions += 1;
        // `ReturnObserver`: the return a `jr ra` began is done once its delay slot has run.
        if HOOKED && self.hooks.return_after_slot && self.in_delay_slot {
            self.hooks.return_after_slot = false;
            self.hooks.note_return();
        }
        if bus.cycles >= self.run.timer_due {
            self.timer_reached(bus);
        }
        self.last_count = bus.count();
        Ok(instruction)
    }

    #[inline(always)]
    fn fetch_instruction<const HOOKED: bool>(&mut self, bus: &mut MemoryBus) -> Exec<u32> {
        let pc = self.pc;
        if pc & 3 != 0 {
            return Err(self.raise(code::ADDRESS_ERROR_LOAD, pc));
        }
        if pc.wrapping_sub(KERNEL_DIRECT_BASE) < KERNEL_DIRECT_SIZE && self.run.mode == Mode::Kernel {
            let physical = (pc as u32) & 0x1FFF_FFFF;
            if HOOKED && self.hooks.cdl_any {
                if let Some((sp, off)) = physical_space(bus, physical) {
                    self.hooks.mark_cdl_exec(sp as usize, off as usize);
                }
            }
            if (physical as usize) < bus.rdram.len() {
                if bus.dp.read_marked(physical) {
                    bus.dp.wait_read(physical, 4, site::FETCH);
                }
                return Ok(bus.rdram.be32(physical));
            }
            return Ok(bus.read32(physical));
        }
        let access = self.mirrored(pc, 4);
        let physical = self.translate_access(access, pc, false)?;
        if HOOKED && self.hooks.cdl_any {
            if let Some((sp, off)) = physical_space(bus, physical) {
                self.hooks.mark_cdl_exec(sp as usize, off as usize);
            }
        }
        Ok(bus.read32(physical))
    }

    /// `Translate`: the access and the address a fault names are the same word.
    #[inline(always)]
    pub fn translate(&mut self, address: u64, store: bool) -> Exec<u32> {
        self.translate_access(address, address, store)
    }

    #[inline(always)]
    pub fn translate_access(&mut self, access: u64, fault: u64, store: bool) -> Exec<u32> {
        if access.wrapping_sub(KERNEL_DIRECT_BASE) < KERNEL_DIRECT_SIZE && self.run.mode == Mode::Kernel {
            return Ok((access as u32) & 0x1FFF_FFFF);
        }
        if !self.reverse_endian()
            && let Some(physical) = self.soft_tlb.lookup(access, store)
        {
            return Ok(physical);
        }
        self.translate_slow(access, fault, store)
    }

    #[inline(never)]
    fn translate_slow(&mut self, access: u64, fault: u64, store: bool) -> Exec<u32> {
        match segments::decode(access, self.run.mode, self.wide_addressing()) {
            Segment::Illegal => Err(self.raise(if store { code::ADDRESS_ERROR_STORE } else { code::ADDRESS_ERROR_LOAD }, fault)),
            Segment::Direct(physical) => {
                if !self.reverse_endian() {
                    self.soft_tlb.insert(access, physical, true);
                }
                Ok(physical)
            }
            Segment::Mapped => match self.tlb.try_translate_detail(access, self.cop0[ENTRY_HI], store) {
                (TlbResult::Mapped(physical), dirty) => {
                    if !self.reverse_endian() {
                        self.soft_tlb.insert(access, physical, dirty);
                    }
                    Ok(physical)
                }
                (TlbResult::NotWritable, _) => Err(self.raise(code::TLB_MODIFICATION, fault)),
                (TlbResult::Invalid, _) => Err(self.raise(if store { code::TLB_STORE } else { code::TLB_LOAD }, fault)),
                (TlbResult::Missing, _) => Err(self.raise_with(if store { code::TLB_STORE } else { code::TLB_LOAD }, fault, true, 0)),
            },
        }
    }

    /// `ReverseEndian`: in user mode the bit mirrors every access inside its doubleword.
    #[inline(always)]
    pub fn reverse_endian(&self) -> bool {
        self.run.mode == Mode::User && (self.cop0[STATUS] & STATUS_REVERSE_ENDIAN) != 0
    }

    #[inline(always)]
    fn mirrored(&self, address: u64, size: u32) -> u64 {
        if self.reverse_endian() { (address ^ 7) & !(size as u64 - 1) } else { address }
    }

    #[inline(always)]
    pub fn raise(&mut self, code: u32, address: u64) -> Raised {
        self.raise_with(code, address, false, 0)
    }

    #[inline(always)]
    pub fn raise_with(&mut self, code: u32, address: u64, refill: bool, coprocessor: u32) -> Raised {
        self.run.fault = Fault { code, address, in_delay_slot: self.in_delay_slot, refill, coprocessor };
        Raised
    }

    #[inline(always)]
    pub fn write(&mut self, register: usize, value: u64) {
        if register != 0 {
            self.gpr[register] = value;
        }
    }

    #[inline(always)]
    pub fn write32(&mut self, register: usize, value: u32) {
        self.write(register, value as i32 as i64 as u64);
    }

    #[inline(always)]
    pub fn read(&self, register: usize) -> u64 {
        self.gpr[register]
    }

    /// `Branch`: the slot runs next; a branch to itself marks where the idle loop may be.
    #[inline(always)]
    pub(crate) fn branch(&mut self, target: u64) {
        if target == self.current_pc {
            self.run.idle_at = target;
        }
        self.next_pc = target;
        self.branch_pending = true;
    }

    #[inline(always)]
    pub(crate) fn execute<const HOOKED: bool>(&mut self, bus: &mut MemoryBus, instruction: u32) -> Exec {
        let op = instruction >> 26;
        if self.run.mode != Mode::Kernel && !self.wide_addressing() && is_doubleword(op, instruction) {
            return Err(self.raise(code::RESERVED_INSTRUCTION, self.current_pc));
        }
        let i = instruction;
        match op {
            0x00 => return self.special::<HOOKED>(bus, i),
            0x01 => return self.regimm::<HOOKED>(i),
            0x02 => {
                if HOOKED {
                    self.hooks.step_ctrl_flags |= crate::cpu::hooks::trace_rec::BRANCH_TAKEN;
                    self.hooks.pending_target_cdl |= crate::cpu::hooks::cdl::JUMP_TARGET as u8;
                }
                self.branch(self.jump_target(i));
            }
            0x03 => {
                self.write(31, self.next_pc);
                let target = self.jump_target(i);
                if HOOKED {
                    if self.hooks.calls {
                        self.hooks.note_call(self.current_pc, target);
                    }
                    self.hooks.step_ctrl_flags |= crate::cpu::hooks::trace_rec::BRANCH_TAKEN | crate::cpu::hooks::trace_rec::CALL;
                    self.hooks.pending_target_cdl |= crate::cpu::hooks::cdl::SUB_ENTRY as u8;
                }
                self.branch(target);
            }
            0x04 => self.branch_if::<HOOKED>(self.read(rs(i)) == self.read(rt(i)), i, false, false),
            0x05 => self.branch_if::<HOOKED>(self.read(rs(i)) != self.read(rt(i)), i, false, false),
            0x06 => self.branch_if::<HOOKED>(self.read(rs(i)) as i64 <= 0, i, false, false),
            0x07 => self.branch_if::<HOOKED>(self.read(rs(i)) as i64 > 0, i, false, false),
            0x08 => return self.add_immediate(i, true),
            0x09 => return self.add_immediate(i, false),
            0x0A => self.write(rt(i), ((self.read(rs(i)) as i64) < signed_immediate(i)) as u64),
            0x0B => self.write(rt(i), (self.read(rs(i)) < signed_immediate(i) as u64) as u64),
            0x0C => self.write(rt(i), self.read(rs(i)) & immediate(i)),
            0x0D => self.write(rt(i), self.read(rs(i)) | immediate(i)),
            0x0E => self.write(rt(i), self.read(rs(i)) ^ immediate(i)),
            0x0F => self.write32(rt(i), (immediate(i) << 16) as u32),
            0x10 => return self.execute_cop0(bus, i),
            0x11 => return self.execute_cop1(i),
            0x12 => return self.execute_cop2(i),
            0x14 => self.branch_if::<HOOKED>(self.read(rs(i)) == self.read(rt(i)), i, true, false),
            0x15 => self.branch_if::<HOOKED>(self.read(rs(i)) != self.read(rt(i)), i, true, false),
            0x16 => self.branch_if::<HOOKED>(self.read(rs(i)) as i64 <= 0, i, true, false),
            0x17 => self.branch_if::<HOOKED>(self.read(rs(i)) as i64 > 0, i, true, false),
            0x18 => return self.add_immediate64(i, true),
            0x19 => return self.add_immediate64(i, false),
            0x1A => return self.load_double_left_in::<HOOKED>(bus, i),
            0x1B => return self.load_double_right_in::<HOOKED>(bus, i),
            0x20 => return self.load_in::<HOOKED>(bus, i, 1, true),
            0x21 => return self.load_in::<HOOKED>(bus, i, 2, true),
            0x22 => return self.load_word_left_in::<HOOKED>(bus, i),
            0x23 => return self.load_in::<HOOKED>(bus, i, 4, true),
            0x24 => return self.load_in::<HOOKED>(bus, i, 1, false),
            0x25 => return self.load_in::<HOOKED>(bus, i, 2, false),
            0x26 => return self.load_word_right_in::<HOOKED>(bus, i),
            0x27 => return self.load_in::<HOOKED>(bus, i, 4, false),
            0x2F => return self.cache(i),
            0x31 => return self.load_cop1_in::<HOOKED>(bus, i, false),
            0x35 => return self.load_cop1_in::<HOOKED>(bus, i, true),
            0x39 => _ = self.store_cop1_in::<HOOKED>(bus, i, false)?,
            0x3D => _ = self.store_cop1_in::<HOOKED>(bus, i, true)?,
            0x30 => return self.load_linked_in::<HOOKED>(bus, i, 4),
            0x34 => return self.load_linked_in::<HOOKED>(bus, i, 8),
            0x37 => return self.load_in::<HOOKED>(bus, i, 8, false),
            0x28 => _ = self.store::<HOOKED>(bus, i, 1)?,
            0x29 => _ = self.store::<HOOKED>(bus, i, 2)?,
            0x2A => _ = self.store_word_left_in::<HOOKED>(bus, i)?,
            0x2B => _ = self.store::<HOOKED>(bus, i, 4)?,
            0x2C => _ = self.store_double_left_in::<HOOKED>(bus, i)?,
            0x2D => _ = self.store_double_right_in::<HOOKED>(bus, i)?,
            0x2E => _ = self.store_word_right_in::<HOOKED>(bus, i)?,
            0x38 => _ = self.store_conditional::<HOOKED>(bus, i, 4)?,
            0x3C => _ = self.store_conditional::<HOOKED>(bus, i, 8)?,
            0x3F => _ = self.store::<HOOKED>(bus, i, 8)?,
            _ => return Err(self.raise(code::RESERVED_INSTRUCTION, self.current_pc)),
        }
        Ok(())
    }

    #[inline(always)]
    pub(crate) fn special<const HOOKED: bool>(&mut self, bus: &mut MemoryBus, i: u32) -> Exec {
        let _ = bus;
        match i & 0x3F {
            0x00 => self.write32(rd(i), (self.read(rt(i)) as u32) << sa(i)),
            0x02 => self.write32(rd(i), (self.read(rt(i)) as u32) >> sa(i)),
            0x03 => self.shift_right_arithmetic(i, sa(i)),
            0x04 => self.write32(rd(i), (self.read(rt(i)) as u32) << (self.read(rs(i)) & 0x1F)),
            0x06 => self.write32(rd(i), (self.read(rt(i)) as u32) >> (self.read(rs(i)) & 0x1F)),
            0x07 => self.shift_right_arithmetic(i, (self.read(rs(i)) & 0x1F) as u32),
            0x08 => self.jump_register::<HOOKED>(i, false),
            0x09 => self.jump_register::<HOOKED>(i, true),
            0x0F => {}
            0x0C => return Err(self.raise(code::SYSCALL, self.current_pc)),
            0x0D => return Err(self.raise(code::BREAKPOINT, self.current_pc)),
            0x10 => self.write(rd(i), self.hi),
            0x11 => self.hi = self.read(rs(i)),
            0x12 => self.write(rd(i), self.lo),
            0x13 => self.lo = self.read(rs(i)),
            0x14 => self.write(rd(i), self.read(rt(i)) << (self.read(rs(i)) & 0x3F)),
            0x16 => self.write(rd(i), self.read(rt(i)) >> (self.read(rs(i)) & 0x3F)),
            0x17 => self.write(rd(i), ((self.read(rt(i)) as i64) >> (self.read(rs(i)) & 0x3F)) as u64),
            0x18 => self.multiply(i, false),
            0x19 => self.multiply(i, true),
            0x1A => self.divide(i, false),
            0x1B => self.divide(i, true),
            0x1C => self.multiply_double(i, false),
            0x1D => self.multiply_double(i, true),
            0x1E => self.divide_double(i, false),
            0x1F => self.divide_double(i, true),
            0x20 => return self.add(i, true),
            0x21 => return self.add(i, false),
            0x22 => return self.subtract(i, true),
            0x23 => return self.subtract(i, false),
            0x24 => self.write(rd(i), self.read(rs(i)) & self.read(rt(i))),
            0x25 => self.write(rd(i), self.read(rs(i)) | self.read(rt(i))),
            0x26 => self.write(rd(i), self.read(rs(i)) ^ self.read(rt(i))),
            0x27 => self.write(rd(i), !(self.read(rs(i)) | self.read(rt(i)))),
            0x2A => self.write(rd(i), ((self.read(rs(i)) as i64) < (self.read(rt(i)) as i64)) as u64),
            0x2B => self.write(rd(i), (self.read(rs(i)) < self.read(rt(i))) as u64),
            0x2C => return self.add64(i, true),
            0x2D => return self.add64(i, false),
            0x2E => return self.subtract64(i, true),
            0x2F => return self.subtract64(i, false),
            0x30..=0x34 | 0x36 => return self.execute_trap(i),
            0x38 => self.write(rd(i), self.read(rt(i)) << sa(i)),
            0x3A => self.write(rd(i), self.read(rt(i)) >> sa(i)),
            0x3B => self.write(rd(i), ((self.read(rt(i)) as i64) >> sa(i)) as u64),
            0x3C => self.write(rd(i), self.read(rt(i)) << (sa(i) + 32)),
            0x3E => self.write(rd(i), self.read(rt(i)) >> (sa(i) + 32)),
            0x3F => self.write(rd(i), ((self.read(rt(i)) as i64) >> (sa(i) + 32)) as u64),
            _ => return Err(self.raise(code::RESERVED_INSTRUCTION, self.current_pc)),
        }
        Ok(())
    }

    pub(crate) fn regimm<const HOOKED: bool>(&mut self, i: u32) -> Exec {
        let value = self.read(rs(i)) as i64;
        match rt(i) {
            0x00 => self.branch_if::<HOOKED>(value < 0, i, false, false),
            0x01 => self.branch_if::<HOOKED>(value >= 0, i, false, false),
            0x02 => self.branch_if::<HOOKED>(value < 0, i, true, false),
            0x03 => self.branch_if::<HOOKED>(value >= 0, i, true, false),
            0x08..=0x0C | 0x0E => return self.execute_trap_immediate(i),
            0x10 => self.branch_if::<HOOKED>(value < 0, i, false, true),
            0x11 => self.branch_if::<HOOKED>(value >= 0, i, false, true),
            0x12 => self.branch_if::<HOOKED>(value < 0, i, true, true),
            0x13 => self.branch_if::<HOOKED>(value >= 0, i, true, true),
            _ => return Err(self.raise(code::RESERVED_INSTRUCTION, self.current_pc)),
        }
        Ok(())
    }

    /// `ShiftRightArithmetic`: the whole register shifted, then truncated.
    #[inline(always)]
    pub(crate) fn shift_right_arithmetic(&mut self, i: u32, amount: u32) {
        self.write32(rd(i), ((self.read(rt(i)) as i64) >> amount) as u32);
    }

    pub(crate) fn add_immediate(&mut self, i: u32, trap: bool) -> Exec {
        let left = self.read(rs(i)) as u32 as i32;
        let right = signed_immediate(i) as i32;
        let result = left.wrapping_add(right);
        if trap && overflowed_add(left as i64, right as i64, result as i64) {
            return Err(self.raise(code::OVERFLOW, self.current_pc));
        }
        self.write32(rt(i), result as u32);
        Ok(())
    }

    pub(crate) fn add_immediate64(&mut self, i: u32, trap: bool) -> Exec {
        let left = self.read(rs(i)) as i64;
        let right = signed_immediate(i);
        let result = left.wrapping_add(right);
        if trap && overflowed_add(left, right, result) {
            return Err(self.raise(code::OVERFLOW, self.current_pc));
        }
        self.write(rt(i), result as u64);
        Ok(())
    }

    pub(crate) fn add(&mut self, i: u32, trap: bool) -> Exec {
        let left = self.read(rs(i)) as u32 as i32;
        let right = self.read(rt(i)) as u32 as i32;
        let result = left.wrapping_add(right);
        if trap && overflowed_add(left as i64, right as i64, result as i64) {
            return Err(self.raise(code::OVERFLOW, self.current_pc));
        }
        self.write32(rd(i), result as u32);
        Ok(())
    }

    pub(crate) fn subtract(&mut self, i: u32, trap: bool) -> Exec {
        let left = self.read(rs(i)) as u32 as i32;
        let right = self.read(rt(i)) as u32 as i32;
        let result = left.wrapping_sub(right);
        if trap && overflowed_subtract(left as i64, right as i64, result as i64) {
            return Err(self.raise(code::OVERFLOW, self.current_pc));
        }
        self.write32(rd(i), result as u32);
        Ok(())
    }

    pub(crate) fn add64(&mut self, i: u32, trap: bool) -> Exec {
        let left = self.read(rs(i)) as i64;
        let right = self.read(rt(i)) as i64;
        let result = left.wrapping_add(right);
        if trap && overflowed_add(left, right, result) {
            return Err(self.raise(code::OVERFLOW, self.current_pc));
        }
        self.write(rd(i), result as u64);
        Ok(())
    }

    pub(crate) fn subtract64(&mut self, i: u32, trap: bool) -> Exec {
        let left = self.read(rs(i)) as i64;
        let right = self.read(rt(i)) as i64;
        let result = left.wrapping_sub(right);
        if trap && overflowed_subtract(left, right, result) {
            return Err(self.raise(code::OVERFLOW, self.current_pc));
        }
        self.write(rd(i), result as u64);
        Ok(())
    }

    /// `BranchIf`: the link happens whether or not the branch is taken; a likely branch not taken throws its slot away.
    #[inline(always)]
    pub(crate) fn branch_if<const HOOKED: bool>(&mut self, taken: bool, i: u32, likely: bool, link: bool) {
        if link {
            self.write(31, self.next_pc);
        }
        if taken {
            let target = self.pc.wrapping_add((signed_immediate(i) << 2) as u64);
            if HOOKED {
                if link && self.hooks.calls {
                    self.hooks.note_call(self.current_pc, target);
                }
                self.hooks.step_ctrl_flags |= crate::cpu::hooks::trace_rec::BRANCH_TAKEN | if link { crate::cpu::hooks::trace_rec::CALL } else { 0 };
                self.hooks.pending_target_cdl |= if link { crate::cpu::hooks::cdl::SUB_ENTRY } else { crate::cpu::hooks::cdl::JUMP_TARGET } as u8;
            }
            self.branch(target);
            return;
        }
        if likely {
            self.pc = self.next_pc;
            self.next_pc = self.pc.wrapping_add(4);
            return;
        }
        self.branch_pending = true;
    }

    /// `JumpTarget`: the low 28 bits of the address the delay slot sits at, replaced.
    #[inline(always)]
    pub(crate) fn jump_target(&self, i: u32) -> u64 {
        (self.pc & 0xFFFF_FFFF_F000_0000) | (((i & 0x03FF_FFFF) << 2) as u64)
    }

    #[inline(always)]
    pub(crate) fn jump_register<const HOOKED: bool>(&mut self, i: u32, link: bool) {
        let target = self.read(rs(i));
        if link {
            self.write(rd(i), self.next_pc);
        }
        // A `jalr` is a call and a `jr` through `ra` a return, the conventions `bt` reads (Mars_Debug.md §2).
        if HOOKED {
            if self.hooks.calls {
                if link {
                    self.hooks.note_call(self.current_pc, target);
                } else if rs(i) == 31 {
                    self.hooks.return_after_slot = true;
                }
            }
            self.hooks.step_ctrl_flags |= crate::cpu::hooks::trace_rec::BRANCH_TAKEN
                | if link {
                    crate::cpu::hooks::trace_rec::CALL
                } else if rs(i) == 31 {
                    crate::cpu::hooks::trace_rec::RETURN
                } else {
                    0
                };
            self.hooks.pending_target_cdl |= if link { crate::cpu::hooks::cdl::SUB_ENTRY } else { crate::cpu::hooks::cdl::JUMP_TARGET } as u8;
        }
        self.branch(target);
    }

    #[inline(always)]
    pub(crate) fn effective_address(&self, i: u32) -> u64 {
        self.read(rs(i)).wrapping_add(signed_immediate(i) as u64)
    }

    /// `RequireAlignment`: a misaligned access faults before anything is read or written.
    #[inline(always)]
    fn require_alignment(&mut self, address: u64, size: u32, code: u32) -> Exec {
        if address & (size as u64 - 1) != 0 {
            return Err(self.raise(code, address));
        }
        Ok(())
    }

    #[inline(always)]
    pub(crate) fn load(&mut self, bus: &mut MemoryBus, i: u32, size: u32, signed: bool) -> Exec {
        self.load_in::<false>(bus, i, size, signed)
    }

    #[inline(always)]
    pub(crate) fn load_in<const HOOKED: bool>(&mut self, bus: &mut MemoryBus, i: u32, size: u32, signed: bool) -> Exec {
        let address = self.effective_address(i);
        self.require_alignment(address, size, code::ADDRESS_ERROR_LOAD)?;
        let physical = self.translate_access(self.mirrored(address, size), address, false)?;
        let raw = if (physical as usize) < bus.rdram.len() {
            if bus.dp.read_marked(physical) {
                bus.dp.wait_read(physical, size, site::LOAD);
            }
            bus.rdram.read(physical, size)
        } else {
            bus.load(physical, size)
        };
        if HOOKED {
            self.report_load(bus, physical, size, raw);
        }
        let value = if !signed {
            raw
        } else {
            match size {
                1 => raw as u8 as i8 as i64 as u64,
                2 => raw as u16 as i16 as i64 as u64,
                4 => raw as u32 as i32 as i64 as u64,
                _ => raw,
            }
        };
        self.write(rt(i), value);
        Ok(())
    }

    /// `Store`: an aligned RDRAM store is the bytes named, unless the MI repeats it; returns where it landed, or `THROUGH_BUS`.
    #[inline(always)]
    pub(crate) fn store<const HOOKED: bool>(&mut self, bus: &mut MemoryBus, i: u32, size: u32) -> Exec<u32> {
        let address = self.effective_address(i);
        self.require_alignment(address, size, code::ADDRESS_ERROR_STORE)?;
        let physical = self.translate_access(self.mirrored(address, size), address, true)?;
        let value = self.read(rt(i));
        if (physical as usize) < bus.rdram.len() && !bus.mi.repeating {
            if bus.dp.write_marked(physical) {
                bus.dp.wait_write(physical, size, site::STORE);
            }
            bus.rdram.write(physical, value, size);
            bus.bump_page_gen(physical);
            if HOOKED {
                self.report_store_hooked(bus, physical, size, value);
            }
            return Ok(physical);
        }
        bus.store(physical, value, size);
        if HOOKED {
            self.report_store_hooked(bus, physical, size, value);
        }
        Ok(THROUGH_BUS)
    }

    /// `MemoryBus.Report`: what the store left, byte by byte in the memory it landed in; a latching window reports its whole word.
    #[inline(never)]
    fn report_store(&mut self, bus: &MemoryBus, physical: u32, size: u32) {
        use crate::ffi::space;
        use crate::memory::bus_access::{latches_whole_words, map, sp_memory};
        let whole = latches_whole_words(physical);
        let (first, count) = if whole && size < 8 { (physical & !3, 4) } else { (physical, size) };
        let pc = self.current_pc;
        for at in first..first.wrapping_add(count) {
            if (at as usize) < bus.rdram.len() {
                self.hooks.note_write(space::RDRAM, at, bus.rdram[at as usize], pc);
            } else if let Some((imem, offset)) = sp_memory(at) {
                let bank = if imem { &bus.sp_imem[..] } else { &bus.sp_dmem[..] };
                self.hooks.note_write(if imem { space::IMEM } else { space::DMEM }, offset, bank[offset as usize], pc);
            } else if at.wrapping_sub(map::PIF_RAM_BASE) < map::PIF_RAM_SIZE {
                let offset = at - map::PIF_RAM_BASE;
                self.hooks.note_write(space::PIF_RAM, offset, bus.pif_ram[offset as usize], pc);
            }
        }
    }

    /// `LoadLinked`: the load arms the link; the address is taken again after the load, as C# takes it.
    pub(crate) fn load_linked_in<const HOOKED: bool>(&mut self, bus: &mut MemoryBus, i: u32, size: u32) -> Exec {
        self.load_in::<HOOKED>(bus, i, size, size == 4)?;
        self.linked_flag = true;
        let address = self.effective_address(i);
        let physical = self.translate(address, false)?;
        self.cop0[LINKED_ADDRESS] = (physical >> 4) as u64;
        Ok(())
    }

    pub(crate) fn store_conditional<const HOOKED: bool>(&mut self, bus: &mut MemoryBus, i: u32, size: u32) -> Exec<u32> {
        let landed = if self.linked_flag { self.store::<HOOKED>(bus, i, size)? } else { NOT_STORED };
        self.write(rt(i), self.linked_flag as u64);
        self.linked_flag = false;
        Ok(landed)
    }

    /// `Cache`: nothing is cached, but the address is still checked.
    pub(crate) fn cache(&mut self, i: u32) -> Exec {
        let address = self.effective_address(i);
        self.require_alignment(address, 4, code::ADDRESS_ERROR_LOAD)?;
        self.translate(address, false)?;
        Ok(())
    }

    pub(crate) fn load_word_left_in<const HOOKED: bool>(&mut self, bus: &mut MemoryBus, i: u32) -> Exec {
        let address = self.effective_address(i);
        let access = self.mirrored(address, 1);
        let shift = (access & 3) as u32 * 8;
        let physical = self.translate_access(access & !3, address, false)?;
        let word = bus.read32(physical);
        if HOOKED {
            self.report_load(bus, physical, 4, word as u64);
        }
        let kept = if shift == 0 { 0 } else { (self.read(rt(i)) as u32) & ((1u32 << shift) - 1) };
        self.write32(rt(i), (word << shift) | kept);
        Ok(())
    }

    pub(crate) fn load_word_right_in<const HOOKED: bool>(&mut self, bus: &mut MemoryBus, i: u32) -> Exec {
        let address = self.effective_address(i);
        let access = self.mirrored(address, 1);
        let shift = (3 - (access & 3) as u32) * 8;
        let physical = self.translate_access(access & !3, address, false)?;
        let word = bus.read32(physical);
        if HOOKED {
            self.report_load(bus, physical, 4, word as u64);
        }
        let previous = self.read(rt(i));
        let merged = (word >> shift) | ((previous as u32) & !(0xFFFF_FFFFu32 >> shift));
        if shift == 0 {
            self.write32(rt(i), merged);
        } else {
            self.write(rt(i), (previous & 0xFFFF_FFFF_0000_0000) | merged as u64);
        }
        Ok(())
    }

    pub(crate) fn load_double_left_in<const HOOKED: bool>(&mut self, bus: &mut MemoryBus, i: u32) -> Exec {
        let address = self.effective_address(i);
        let access = self.mirrored(address, 1);
        let shift = (access & 7) as u32 * 8;
        let physical = self.translate_access(access & !7, address, false)?;
        let value = bus.read64(physical);
        if HOOKED {
            self.report_load(bus, physical, 8, value);
        }
        let kept = if shift == 0 { 0 } else { self.read(rt(i)) & ((1u64 << shift) - 1) };
        self.write(rt(i), (value << shift) | kept);
        Ok(())
    }

    pub(crate) fn load_double_right_in<const HOOKED: bool>(&mut self, bus: &mut MemoryBus, i: u32) -> Exec {
        let address = self.effective_address(i);
        let access = self.mirrored(address, 1);
        let shift = (7 - (access & 7) as u32) * 8;
        let physical = self.translate_access(access & !7, address, false)?;
        let value = bus.read64(physical);
        if HOOKED {
            self.report_load(bus, physical, 8, value);
        }
        let kept = self.read(rt(i)) & !(u64::MAX >> shift);
        self.write(rt(i), (value >> shift) | kept);
        Ok(())
    }

    pub(crate) fn store_word_left(&mut self, bus: &mut MemoryBus, i: u32) -> Exec<u32> {
        self.store_word_left_in::<false>(bus, i)
    }

    pub(crate) fn store_word_left_in<const HOOKED: bool>(&mut self, bus: &mut MemoryBus, i: u32) -> Exec<u32> {
        let address = self.effective_address(i);
        let access = self.mirrored(address, 1);
        let shift = (access & 3) as u32 * 8;
        let physical = self.translate_access(access & !3, address, true)?;
        let kept = bus.read32(physical) & !(0xFFFF_FFFFu32 >> shift);
        let word = kept | ((self.read(rt(i)) as u32) >> shift);
        bus.write32(physical, word);
        if HOOKED {
            self.report_store_hooked(bus, physical, 4, word as u64);
        }
        Ok(landed(bus, physical))
    }

    pub(crate) fn store_word_right(&mut self, bus: &mut MemoryBus, i: u32) -> Exec<u32> {
        self.store_word_right_in::<false>(bus, i)
    }

    pub(crate) fn store_word_right_in<const HOOKED: bool>(&mut self, bus: &mut MemoryBus, i: u32) -> Exec<u32> {
        let address = self.effective_address(i);
        let access = self.mirrored(address, 1);
        let shift = (3 - (access & 3) as u32) * 8;
        let physical = self.translate_access(access & !3, address, true)?;
        let kept = if shift == 0 { 0 } else { bus.read32(physical) & ((1u32 << shift) - 1) };
        let word = kept | ((self.read(rt(i)) as u32) << shift);
        bus.write32(physical, word);
        if HOOKED {
            self.report_store_hooked(bus, physical, 4, word as u64);
        }
        Ok(landed(bus, physical))
    }

    pub(crate) fn store_double_left(&mut self, bus: &mut MemoryBus, i: u32) -> Exec<u32> {
        self.store_double_left_in::<false>(bus, i)
    }

    pub(crate) fn store_double_left_in<const HOOKED: bool>(&mut self, bus: &mut MemoryBus, i: u32) -> Exec<u32> {
        let address = self.effective_address(i);
        let access = self.mirrored(address, 1);
        let shift = (access & 7) as u32 * 8;
        let physical = self.translate_access(access & !7, address, true)?;
        let kept = bus.read64(physical) & !(u64::MAX >> shift);
        let val = kept | (self.read(rt(i)) >> shift);
        bus.write64(physical, val);
        if HOOKED {
            self.report_store_hooked(bus, physical, 8, val);
        }
        Ok(landed(bus, physical))
    }

    pub(crate) fn store_double_right(&mut self, bus: &mut MemoryBus, i: u32) -> Exec<u32> {
        self.store_double_right_in::<false>(bus, i)
    }

    pub(crate) fn store_double_right_in<const HOOKED: bool>(&mut self, bus: &mut MemoryBus, i: u32) -> Exec<u32> {
        let address = self.effective_address(i);
        let access = self.mirrored(address, 1);
        let shift = (7 - (access & 7) as u32) * 8;
        let physical = self.translate_access(access & !7, address, true)?;
        let kept = if shift == 0 { 0 } else { bus.read64(physical) & ((1u64 << shift) - 1) };
        let val = kept | (self.read(rt(i)) << shift);
        bus.write64(physical, val);
        if HOOKED {
            self.report_store_hooked(bus, physical, 8, val);
        }
        Ok(landed(bus, physical))
    }

    pub(crate) fn multiply(&mut self, i: u32, unsigned: bool) {
        let result: i64 = if unsigned {
            ((self.read(rs(i)) as u32 as u64) * (self.read(rt(i)) as u32 as u64)) as i64
        } else {
            (self.read(rs(i)) as i64).wrapping_mul(sign_extend_operand(self.read(rt(i))))
        };
        self.lo = result as i32 as i64 as u64;
        self.hi = (result >> 32) as i32 as i64 as u64;
        self.extra_cycles = MULTIPLY_STALL;
    }

    pub(crate) fn multiply_double(&mut self, i: u32, unsigned: bool) {
        let left = self.read(rs(i));
        let right = self.read(rt(i));
        if unsigned {
            let product = left as u128 * right as u128;
            self.lo = product as u64;
            self.hi = (product >> 64) as u64;
        } else {
            let product = (left as i64 as i128) * (right as i64 as i128);
            self.lo = product as u64;
            self.hi = (product >> 64) as u64;
        }
        self.extra_cycles = MULTIPLY_DOUBLE_STALL;
    }

    /// Division by zero and the one overflowing case have defined results rather than an exception.
    pub(crate) fn divide(&mut self, i: u32, unsigned: bool) {
        self.extra_cycles = DIVIDE_STALL;
        if unsigned {
            let left = self.read(rs(i)) as u32;
            let right = self.read(rt(i)) as u32;
            if right == 0 {
                self.lo = u64::MAX;
                self.hi = left as i32 as i64 as u64;
                return;
            }
            self.lo = (left / right) as i32 as i64 as u64;
            self.hi = (left % right) as i32 as i64 as u64;
            return;
        }
        let left = self.read(rs(i)) as u32 as i32;
        let right = self.read(rt(i)) as u32 as i32;
        if right == 0 {
            self.lo = if left < 0 { 1 } else { u64::MAX };
            self.hi = left as i64 as u64;
            return;
        }
        if left == i32::MIN && right == -1 {
            self.lo = i32::MIN as i64 as u64;
            self.hi = 0;
            return;
        }
        self.lo = (left / right) as i64 as u64;
        self.hi = (left % right) as i64 as u64;
    }

    pub(crate) fn divide_double(&mut self, i: u32, unsigned: bool) {
        self.extra_cycles = DIVIDE_DOUBLE_STALL;
        if unsigned {
            let left = self.read(rs(i));
            let right = self.read(rt(i));
            if right == 0 {
                self.lo = u64::MAX;
                self.hi = left;
                return;
            }
            self.lo = left / right;
            self.hi = left % right;
            return;
        }
        let left = self.read(rs(i)) as i64;
        let right = self.read(rt(i)) as i64;
        if right == 0 {
            self.lo = if left < 0 { 1 } else { u64::MAX };
            self.hi = left as u64;
            return;
        }
        if left == i64::MIN && right == -1 {
            self.lo = i64::MIN as u64;
            self.hi = 0;
            return;
        }
        self.lo = (left / right) as u64;
        self.hi = (left % right) as u64;
    }

    pub(crate) fn execute_trap(&mut self, i: u32) -> Exec {
        let left = self.read(rs(i));
        let right = self.read(rt(i));
        let condition = match i & 0x3F {
            0x30 => left as i64 >= right as i64,
            0x31 => left >= right,
            0x32 => (left as i64) < right as i64,
            0x33 => left < right,
            0x34 => left == right,
            _ => left != right,
        };
        self.trap_if(condition)
    }

    /// The immediate sign-extends to sixty-four bits even where the comparison is unsigned.
    pub(crate) fn execute_trap_immediate(&mut self, i: u32) -> Exec {
        let left = self.read(rs(i));
        let right = signed_immediate(i);
        let condition = match rt(i) {
            0x08 => left as i64 >= right,
            0x09 => left >= right as u64,
            0x0A => (left as i64) < right,
            0x0B => left < right as u64,
            0x0C => left == right as u64,
            _ => left != right as u64,
        };
        self.trap_if(condition)
    }

    #[inline(always)]
    fn trap_if(&mut self, condition: bool) -> Exec {
        if condition {
            return Err(self.raise(code::TRAP, self.current_pc));
        }
        Ok(())
    }

    /// `ExecuteCop2`: one latch behind a usability bit.
    pub(crate) fn execute_cop2(&mut self, i: u32) -> Exec {
        if self.cop0[STATUS] & STATUS_COP2_USABLE == 0 {
            return Err(self.raise_with(code::COPROCESSOR_UNUSABLE, self.current_pc, false, 2));
        }
        match rs(i) {
            0x00 => self.write32(rt(i), self.cop2_latch as u32),
            0x01 => self.write(rt(i), self.cop2_latch),
            0x02 => self.write32(rt(i), 0),
            0x06 => {}
            0x04 | 0x05 => self.cop2_latch = self.read(rt(i)),
            _ => return Err(self.raise_with(code::RESERVED_INSTRUCTION, self.current_pc, false, 2)),
        }
        Ok(())
    }

    /// `LoadCop1`.
    pub(crate) fn load_cop1(&mut self, bus: &mut MemoryBus, i: u32, wide: bool) -> Exec {
        self.load_cop1_in::<false>(bus, i, wide)
    }

    pub(crate) fn load_cop1_in<const HOOKED: bool>(&mut self, bus: &mut MemoryBus, i: u32, wide: bool) -> Exec {
        self.require_cop1()?;
        let size = if wide { 8 } else { 4 };
        let address = self.effective_address(i);
        self.require_alignment(address, size, code::ADDRESS_ERROR_LOAD)?;
        let physical = self.translate_access(self.mirrored(address, size), address, false)?;
        if wide {
            let value = bus.read64(physical);
            if HOOKED {
                self.report_load(bus, physical, 8, value);
            }
            self.write_fpu_wide(rt(i), value);
        } else {
            let value = bus.read32(physical);
            if HOOKED {
                self.report_load(bus, physical, 4, value as u64);
            }
            self.write_fpu_word(rt(i), value);
        }
        Ok(())
    }

    /// `StoreCop1`: through the bus, never the direct path.
    pub(crate) fn store_cop1(&mut self, bus: &mut MemoryBus, i: u32, wide: bool) -> Exec<u32> {
        self.store_cop1_in::<false>(bus, i, wide)
    }

    pub(crate) fn store_cop1_in<const HOOKED: bool>(&mut self, bus: &mut MemoryBus, i: u32, wide: bool) -> Exec<u32> {
        self.require_cop1()?;
        let size = if wide { 8 } else { 4 };
        let address = self.effective_address(i);
        self.require_alignment(address, size, code::ADDRESS_ERROR_STORE)?;
        let physical = self.translate_access(self.mirrored(address, size), address, true)?;
        if wide {
            let val = self.read_fpu_wide(rt(i));
            bus.write64(physical, val);
            if HOOKED {
                self.report_store_hooked(bus, physical, 8, val);
            }
        } else {
            let val = self.read_fpu_word(rt(i));
            bus.write32(physical, val);
            if HOOKED {
                self.report_store_hooked(bus, physical, 4, val as u64);
            }
        }
        Ok(landed(bus, physical))
    }

    /// Hooked bus tick handling RSP trace/CDL and AI PCM CDL alongside existing RSP coverage.
    #[inline(never)]
    fn tick_bus_hooked<F: Face>(&mut self, bus: &mut MemoryBus, ticks: i64) {
        let trace_rsp = self.hooks.trace_mask & 2 != 0;
        let cdl_imem = self.hooks.cdl_armed[crate::ffi::space::IMEM as usize];
        let cdl_rdram = self.hooks.cdl_armed[crate::ffi::space::RDRAM as usize];
        let samples_before = if cdl_rdram { bus.ai.samples_played } else { 0 };
        let ai_addr_before = if cdl_rdram { bus.ai.address } else { 0 };
        if !bus.sp.processor.halted && (trace_rsp || cdl_imem) {
            bus.cycles += ticks;
            let count = if !F::BYTE {
                if bus.sp.single_step { 1 } else { ticks.max(1) }
            } else if bus.cycles >= round_end(*bus.sp_synced_cycle) || bus.cycles >= *bus.next_event {
                let from = *bus.sp_synced_cycle;
                let to = bus.cycles;
                *bus.sp_synced_cycle = to;
                let steps = rsp_ticks_2_3(from, to);
                if steps <= 0 { 0 } else if bus.sp.single_step { 1 } else { steps }
            } else {
                0
            };
            if count > 0 {
                let was_deferred = *bus.sp_deferred;
                if F::BYTE {
                    *bus.sp_deferred = false;
                    *bus.sp.poll_latched = false;
                }
                for _ in 0..count {
                    if bus.sp.processor.halted {
                        break;
                    }
                    let rpc = bus.sp.processor.pc & 0xFFC;
                    if cdl_imem {
                        self.hooks.mark_cdl_exec(crate::ffi::space::IMEM as usize, rpc as usize);
                    }
                    if trace_rsp {
                        let word = crate::memory::bus_access::be32(&bus.sp_imem[..], rpc);
                        let b = word.to_be_bytes();
                        let cart_pal = bus.cart.as_ref().is_some_and(|c| c.is_pal);
                        let rp = bus.vi.raster_pos(bus.cycles, bus.vi.fields.max(0) as u64, cart_pal);
                        let (reg_count, reg_indices, regs) = snapshot_trace_regs(self.hooks.trace_flags, 2, |r| bus.sp.processor.gpr[r] as u64);
                        self.hooks.trace_log.push_back(emusen_native::core::TraceRecord {
                            size: std::mem::size_of::<emusen_native::core::TraceRecord>() as u32,
                            flags: 0,
                            cycle: bus.cycles as u64,
                            pc: rpc as u64,
                            mem_addr: 0,
                            mem_value: 0,
                            scanline: rp.scanline,
                            dot: rp.dot,
                            disasm_flags: 0,
                            processor: 1,
                            insn_len: 4,
                            reg_count,
                            mem_space: 0xFF,
                            insn_bytes: [b[0], b[1], b[2], b[3], 0, 0, 0, 0],
                            reg_indices,
                            regs,
                        });
                    }
                    bus.rsp_step_one();
                    if bus.sp.single_step {
                        bus.sp.processor.halted = true;
                        break;
                    }
                }
                if F::BYTE {
                    *bus.sp_deferred = was_deferred && !bus.sp.processor.halted;
                }
            }
            if bus.cycles >= *bus.next_event {
                bus.run_events();
            }
        } else {
            bus.tick_traced_in::<F>(ticks);
        }
        if cdl_rdram && bus.ai.samples_played > samples_before {
            let count = ((bus.ai.samples_played - samples_before) as usize).min(1024);
            self.hooks.mark_cdl(crate::ffi::space::RDRAM as usize, ai_addr_before as usize, count * 4, crate::cpu::hooks::cdl::PCM_AUDIO as u8);
        }
    }

    /// Reports a hooked CPU data load to read watches, CDL, trace, and VI read events.
    #[inline(never)]
    fn report_load(&mut self, bus: &MemoryBus, physical: u32, size: u32, value: u64) {
        use crate::cpu::hooks::{cdl, hw_event, trace_cfg};
        use crate::memory::bus_access::map;
        if self.hooks.reads && !self.hooks.read_watch_ranges.is_empty() {
            let pc = self.current_pc as u32;
            for b in 0..size {
                if let Some((sp, off, byte)) = peek_physical_byte(bus, physical.wrapping_add(b)) {
                    self.hooks.shared.note_read(sp, off, byte, pc);
                }
            }
        }
        if self.hooks.cdl_any {
            if let Some((sp, off)) = physical_space(bus, physical) {
                self.hooks.mark_cdl(sp as usize, off as usize, size as usize, cdl::DATA_READ as u8);
            }
        }
        if self.hooks.trace_mask & 1 != 0 && self.hooks.trace_flags & trace_cfg::MEMORY != 0 {
            let sp = physical_space(bus, physical).map_or(0xFF, |(s, _)| s as u8);
            self.hooks.note_trace_mem(false, size, physical as u64, value, sp);
        }
        if self.hooks.event_categories & hw_event::PPU_READ != 0 && physical >= map::VI_BASE && physical < map::VI_BASE + 0x38 {
            let cart_pal = bus.cart.as_ref().is_some_and(|c| c.is_pal);
            let rp = bus.vi.raster_pos(bus.cycles, bus.vi.fields.max(0) as u64, cart_pal);
            self.hooks.push_hw_event(hw_event::PPU_READ, rp.scanline, rp.dot, physical, value as u32, self.current_pc as u32, 0, 0xFF, size as u8);
        }
    }

    /// Reports a hooked CPU data store to write watches/breaks, CDL, trace, and HW events.
    #[inline(never)]
    fn report_store_hooked(&mut self, bus: &MemoryBus, physical: u32, size: u32, value: u64) {
        use crate::cpu::hooks::{cdl, hw_event, trace_cfg};
        use crate::memory::bus_access::map;
        if self.hooks.writes {
            self.report_store(bus, physical, size);
        }
        if self.hooks.cdl_any {
            if let Some((sp, off)) = physical_space(bus, physical) {
                self.hooks.mark_cdl(sp as usize, off as usize, size as usize, cdl::DATA_WRITE as u8);
            }
        }
        if self.hooks.trace_mask & 1 != 0 && self.hooks.trace_flags & trace_cfg::MEMORY != 0 {
            let sp = physical_space(bus, physical).map_or(0xFF, |(s, _)| s as u8);
            self.hooks.note_trace_mem(true, size, physical as u64, value, sp);
        }
        if self.hooks.event_categories != 0 {
            let cat = if physical >= map::VI_BASE && physical < map::VI_BASE + 0x38 {
                hw_event::PPU_WRITE
            } else if physical >= map::DP_COMMAND_BASE && physical < map::DP_COMMAND_BASE + 0x20 {
                hw_event::GPU_CMD
            } else if physical >= map::SP_REGISTERS_BASE && physical < map::SP_REGISTERS_BASE + 0x20 {
                let off = (physical - map::SP_REGISTERS_BASE) & 0x1C;
                if off == 0x08 || off == 0x0C { hw_event::DMA } else { hw_event::COPROCESSOR }
            } else if physical >= map::SP_PC_BASE && physical < map::SP_PC_BASE + 8 {
                hw_event::COPROCESSOR
            } else if (physical >= map::PI_BASE && physical < map::PI_BASE + 0x34) || (physical >= map::SI_BASE && physical < map::SI_BASE + 0x1C) {
                hw_event::DMA
            } else if physical >= map::AI_BASE && physical < map::AI_BASE + 0x18 {
                hw_event::APU
            } else if physical >= map::MI_BASE && physical < map::MI_BASE + 0x10 {
                hw_event::IRQ
            } else {
                0
            };
            if cat != 0 && self.hooks.event_categories & cat != 0 {
                let cart_pal = bus.cart.as_ref().is_some_and(|c| c.is_pal);
                let rp = bus.vi.raster_pos(bus.cycles, bus.vi.fields.max(0) as u64, cart_pal);
                self.hooks.push_hw_event(cat, rp.scanline, rp.dot, physical, value as u32, self.current_pc as u32, 0, 0xFF, size as u8);
            }
        }
    }

    /// Marks a translated virtual target address's first byte in CDL.
    #[inline(never)]
    fn mark_cdl_target(&mut self, bus: &MemoryBus, target: u64, bits: u8) {
        if let Some(pa) = self.peek_translate(self.mirrored(target, 4))
            && let Some((sp, off)) = physical_space(bus, pa)
        {
            self.hooks.mark_cdl(sp as usize, off as usize, 1, bits);
        }
    }

    /// Side-effect-free virtual-to-physical translation for read-ahead inspection.
    fn peek_translate(&self, access: u64) -> Option<u32> {
        if access.wrapping_sub(KERNEL_DIRECT_BASE) < KERNEL_DIRECT_SIZE && self.run.mode == Mode::Kernel {
            return Some((access as u32) & 0x1FFF_FFFF);
        }
        match segments::decode(access, self.run.mode, self.wide_addressing()) {
            Segment::Direct(p) => Some(p),
            Segment::Mapped => match self.tlb.try_translate(access, self.cop0[ENTRY_HI], false) {
                TlbResult::Mapped(p) => Some(p),
                _ => None,
            },
            Segment::Illegal => None,
        }
    }

    /// Side-effect-free read-ahead check for READ_BREAK ranges before executing the instruction at `self.pc`.
    #[inline(never)]
    pub(crate) fn peek_read_ahead(&mut self, bus: &MemoryBus) -> bool {
        if !self.hooks.reads || self.hooks.read_break_ranges.is_empty() {
            return false;
        }
        let pc = self.pc;
        if pc & 3 != 0 {
            return false;
        }
        let Some(fetch_pa) = self.peek_translate(self.mirrored(pc, 4)) else { return false };
        let Some(insn) = peek_physical_be32(bus, fetch_pa) else { return false };
        let op = insn >> 26;
        let (size, aligned_req) = match op {
            0x20 | 0x24 => (1u32, true),
            0x21 | 0x25 => (2u32, true),
            0x23 | 0x27 | 0x30 => (4u32, true),
            0x34 | 0x37 => (8u32, true),
            0x31 if self.run.mode == Mode::Kernel || (self.cop0[STATUS] & STATUS_COP1_USABLE != 0) => (4u32, true),
            0x35 if self.run.mode == Mode::Kernel || (self.cop0[STATUS] & STATUS_COP1_USABLE != 0) => (8u32, true),
            0x22 | 0x26 => (4u32, false),
            0x1A | 0x1B => (8u32, false),
            _ => return false,
        };
        let vaddr = self.effective_address(insn);
        if aligned_req && (vaddr & (size as u64 - 1)) != 0 {
            return false;
        }
        let access = if aligned_req { self.mirrored(vaddr, size) } else { self.mirrored(vaddr, 1) & !(size as u64 - 1) };
        let Some(physical) = self.peek_translate(access) else { return false };
        let mut hit = false;
        for b in 0..size {
            if let Some((sp, off, byte)) = peek_physical_byte(bus, physical.wrapping_add(b))
                && self.hooks.shared.note_read_ahead(sp, off, byte, pc as u32)
            {
                hit = true;
            }
        }
        hit
    }
}

/// Maps a physical address to its `(space_id, offset)` within MarsRT's concrete memory spaces.
#[inline(always)]
pub(crate) fn physical_space(bus: &MemoryBus, physical: u32) -> Option<(u32, u32)> {
    use crate::ffi::space;
    use crate::memory::bus_access::{map, sp_memory};
    if (physical as usize) < bus.rdram.len() {
        return Some((space::RDRAM, physical));
    }
    if let Some((imem, offset)) = sp_memory(physical) {
        return Some((if imem { space::IMEM } else { space::DMEM }, offset));
    }
    if physical.wrapping_sub(map::PIF_RAM_BASE) < map::PIF_RAM_SIZE {
        return Some((space::PIF_RAM, physical - map::PIF_RAM_BASE));
    }
    if physical >= map::CART_DOMAIN1_ADDRESS2 && physical < map::PIF_ROM_BASE {
        let offset = physical - map::CART_DOMAIN1_ADDRESS2;
        if bus.cart.as_ref().is_some_and(|c| (offset as usize) < c.rom.len()) {
            return Some((space::ROM, offset));
        }
    }
    None
}

/// Reads one byte from a physical memory space without mutating hardware state.
fn peek_physical_byte(bus: &MemoryBus, physical: u32) -> Option<(u32, u32, u8)> {
    use crate::ffi::space;
    let (sp, off) = physical_space(bus, physical)?;
    let byte = match sp {
        space::RDRAM => {
            if bus.dp.read_marked(physical) {
                bus.dp.wait_all();
            }
            bus.rdram[off as usize]
        }
        space::DMEM => bus.sp_dmem[off as usize],
        space::IMEM => bus.sp_imem[off as usize],
        space::PIF_RAM => bus.pif_ram[off as usize],
        space::ROM => {
            let word = bus.read_cart32(off & !3);
            (word >> ((3 - (off & 3)) * 8)) as u8
        }
        _ => return None,
    };
    Some((sp, off, byte))
}

/// Reads one big-endian 32-bit word from a physical memory space without side effects.
fn peek_physical_be32(bus: &MemoryBus, physical: u32) -> Option<u32> {
    let b0 = peek_physical_byte(bus, physical)?.2;
    let b1 = peek_physical_byte(bus, physical.wrapping_add(1))?.2;
    let b2 = peek_physical_byte(bus, physical.wrapping_add(2))?.2;
    let b3 = peek_physical_byte(bus, physical.wrapping_add(3))?.2;
    Some(u32::from_be_bytes([b0, b1, b2, b3]))
}

/// What a store reports when it went through the bus's own `Store` (a device, the cartridge, the MI's repeat), which a block leaves after.
pub const THROUGH_BUS: u32 = u32::MAX;
/// What a store conditional reports when its link had gone and nothing was written.
pub const NOT_STORED: u32 = u32::MAX - 1;

/// Where a store through `write32` landed: RDRAM's own bytes, or somewhere a device may answer.
#[inline(always)]
fn landed(bus: &MemoryBus, physical: u32) -> u32 {
    if (physical as usize) < bus.rdram.len() { physical } else { THROUGH_BUS }
}

#[inline(always)]
pub(crate) fn sign_extend_operand(value: u64) -> i64 {
    ((value << (64 - MULTIPLY_OPERAND_BITS)) as i64) >> (64 - MULTIPLY_OPERAND_BITS)
}

/// Captures 8 MIPS GPRs for trace records when `trace_cfg::REGISTERS` is armed.
fn snapshot_trace_regs(trace_flags: u32, reg_offset: u8, read_reg: impl Fn(usize) -> u64) -> (u8, [u8; 8], [u64; 8]) {
    let mut reg_indices = [0u8; 8];
    let mut regs = [0u64; 8];
    if trace_flags & crate::cpu::hooks::trace_cfg::REGISTERS == 0 {
        return (0, reg_indices, regs);
    }
    const SNAP: [usize; 8] = [2, 3, 4, 5, 8, 9, 29, 31];
    for (slot, &r) in SNAP.iter().enumerate() {
        reg_indices[slot] = r as u8 + reg_offset;
        regs[slot] = read_reg(r);
    }
    (8, reg_indices, regs)
}
