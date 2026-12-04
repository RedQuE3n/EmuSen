//! Compact MIPS III (VR4300) and RSP disassembler for debug_disassemble and debug_disassemble_ex.

use emusen_native::core::{Instruction, Reference};

const GPR: [&str; 32] = [
    "zero", "at", "v0", "v1", "a0", "a1", "a2", "a3", "t0", "t1", "t2", "t3", "t4", "t5", "t6", "t7", "s0", "s1", "s2", "s3", "s4", "s5",
    "s6", "s7", "t8", "t9", "k0", "k1", "gp", "sp", "s8", "ra",
];

const COP0: [&str; 32] = [
    "Index", "Random", "EntryLo0", "EntryLo1", "Context", "PageMask", "Wired", "$7", "BadVAddr", "Count", "EntryHi", "Compare", "Status", "Cause",
    "EPC", "PRId", "Config", "LLAddr", "WatchLo", "WatchHi", "XContext", "$21", "$22", "$23", "$24", "$25", "PErr", "CacheErr", "TagLo", "TagHi",
    "ErrorEPC", "$31",
];

fn reg(n: u32) -> &'static str {
    GPR[(n & 31) as usize]
}

fn simm_hex(imm: i16) -> String {
    if imm < 0 { format!("-0x{:X}", imm.unsigned_abs()) } else { format!("0x{:X}", imm as u16) }
}

fn branch_target(pc: u32, word: u32, rsp: bool) -> u32 {
    let off = ((word as i16) as i32).wrapping_shl(2) as u32;
    let t = pc.wrapping_add(4).wrapping_add(off);
    if rsp { t & 0xFFC } else { t }
}

fn jump_target(pc: u32, word: u32, rsp: bool) -> u32 {
    let t = (pc.wrapping_add(4) & 0xF000_0000) | ((word & 0x03FF_FFFF) << 2);
    if rsp { t & 0xFFC } else { t }
}

fn fmt_addr(addr: u32, rsp: bool) -> String {
    if rsp { format!("0x{:03X}", addr & 0xFFC) } else { format!("0x{addr:08X}") }
}

fn decode_special(word: u32) -> (&'static str, String) {
    let rs = (word >> 21) & 31;
    let rt = (word >> 16) & 31;
    let rd = (word >> 11) & 31;
    let sa = (word >> 6) & 31;
    match word & 0x3F {
        0x00 if word == 0 => ("nop", String::new()),
        0x00 => ("sll", format!("{}, {}, {sa}", reg(rd), reg(rt))),
        0x02 => ("srl", format!("{}, {}, {sa}", reg(rd), reg(rt))),
        0x03 => ("sra", format!("{}, {}, {sa}", reg(rd), reg(rt))),
        0x04 => ("sllv", format!("{}, {}, {}", reg(rd), reg(rt), reg(rs))),
        0x06 => ("srlv", format!("{}, {}, {}", reg(rd), reg(rt), reg(rs))),
        0x07 => ("srav", format!("{}, {}, {}", reg(rd), reg(rt), reg(rs))),
        0x08 => ("jr", reg(rs).into()),
        0x09 => ("jalr", if rd == 31 { reg(rs).into() } else { format!("{}, {}", reg(rd), reg(rs)) }),
        0x0C => ("syscall", format!("0x{:X}", (word >> 6) & 0xF_FFFF)),
        0x0D => ("break", format!("0x{:X}", (word >> 6) & 0xF_FFFF)),
        0x0F => ("sync", String::new()),
        0x10 => ("mfhi", reg(rd).into()),
        0x11 => ("mthi", reg(rs).into()),
        0x12 => ("mflo", reg(rd).into()),
        0x13 => ("mtlo", reg(rs).into()),
        0x14 => ("dsllv", format!("{}, {}, {}", reg(rd), reg(rt), reg(rs))),
        0x16 => ("dsrlv", format!("{}, {}, {}", reg(rd), reg(rt), reg(rs))),
        0x17 => ("dsrav", format!("{}, {}, {}", reg(rd), reg(rt), reg(rs))),
        0x18 => ("mult", format!("{}, {}", reg(rs), reg(rt))),
        0x19 => ("multu", format!("{}, {}", reg(rs), reg(rt))),
        0x1A => ("div", format!("{}, {}", reg(rs), reg(rt))),
        0x1B => ("divu", format!("{}, {}", reg(rs), reg(rt))),
        0x1C => ("dmult", format!("{}, {}", reg(rs), reg(rt))),
        0x1D => ("dmultu", format!("{}, {}", reg(rs), reg(rt))),
        0x1E => ("ddiv", format!("{}, {}", reg(rs), reg(rt))),
        0x1F => ("ddivu", format!("{}, {}", reg(rs), reg(rt))),
        0x20 => ("add", format!("{}, {}, {}", reg(rd), reg(rs), reg(rt))),
        0x21 => ("addu", format!("{}, {}, {}", reg(rd), reg(rs), reg(rt))),
        0x22 => ("sub", format!("{}, {}, {}", reg(rd), reg(rs), reg(rt))),
        0x23 => ("subu", format!("{}, {}, {}", reg(rd), reg(rs), reg(rt))),
        0x24 => ("and", format!("{}, {}, {}", reg(rd), reg(rs), reg(rt))),
        0x25 => ("or", format!("{}, {}, {}", reg(rd), reg(rs), reg(rt))),
        0x26 => ("xor", format!("{}, {}, {}", reg(rd), reg(rs), reg(rt))),
        0x27 => ("nor", format!("{}, {}, {}", reg(rd), reg(rs), reg(rt))),
        0x2A => ("slt", format!("{}, {}, {}", reg(rd), reg(rs), reg(rt))),
        0x2B => ("sltu", format!("{}, {}, {}", reg(rd), reg(rs), reg(rt))),
        0x2C => ("dadd", format!("{}, {}, {}", reg(rd), reg(rs), reg(rt))),
        0x2D => ("daddu", format!("{}, {}, {}", reg(rd), reg(rs), reg(rt))),
        0x2E => ("dsub", format!("{}, {}, {}", reg(rd), reg(rs), reg(rt))),
        0x2F => ("dsubu", format!("{}, {}, {}", reg(rd), reg(rs), reg(rt))),
        0x30..=0x34 | 0x36 => {
            let mn = match word & 0x3F {
                0x30 => "tge",
                0x31 => "tgeu",
                0x32 => "tlt",
                0x33 => "tltu",
                0x34 => "teq",
                _ => "tne",
            };
            (mn, format!("{}, {}", reg(rs), reg(rt)))
        }
        0x38 => ("dsll", format!("{}, {}, {sa}", reg(rd), reg(rt))),
        0x3A => ("dsrl", format!("{}, {}, {sa}", reg(rd), reg(rt))),
        0x3B => ("dsra", format!("{}, {}, {sa}", reg(rd), reg(rt))),
        0x3C => ("dsll32", format!("{}, {}, {sa}", reg(rd), reg(rt))),
        0x3E => ("dsrl32", format!("{}, {}, {sa}", reg(rd), reg(rt))),
        0x3F => ("dsra32", format!("{}, {}, {sa}", reg(rd), reg(rt))),
        _ => (".word", format!("0x{word:08X}")),
    }
}

fn decode_cop0(word: u32, rsp: bool) -> (&'static str, String) {
    let rs = (word >> 21) & 31;
    let rt = (word >> 16) & 31;
    let rd = (word >> 11) & 31;
    let cname = if rsp { format!("c{rd}") } else { COP0[rd as usize].to_string() };
    if rs & 0x10 != 0 && !rsp {
        return match word & 0x3F {
            0x01 => ("tlbr", String::new()),
            0x02 => ("tlbwi", String::new()),
            0x06 => ("tlbwr", String::new()),
            0x08 => ("tlbp", String::new()),
            0x18 => ("eret", String::new()),
            _ => (".word", format!("0x{word:08X}")),
        };
    }
    match rs {
        0x00 => ("mfc0", format!("{}, {cname}", reg(rt))),
        0x01 if !rsp => ("dmfc0", format!("{}, {cname}", reg(rt))),
        0x04 => ("mtc0", format!("{}, {cname}", reg(rt))),
        0x05 if !rsp => ("dmtc0", format!("{}, {cname}", reg(rt))),
        _ => (".word", format!("0x{word:08X}")),
    }
}

fn decode_cop1(word: u32) -> (&'static str, String) {
    let rs = (word >> 21) & 31;
    let rt = (word >> 16) & 31;
    let fs = (word >> 11) & 31;
    let fd = (word >> 6) & 31;
    match rs {
        0x00 => ("mfc1", format!("{}, f{fs}", reg(rt))),
        0x01 => ("dmfc1", format!("{}, f{fs}", reg(rt))),
        0x02 => ("cfc1", format!("{}, fcr{fs}", reg(rt))),
        0x04 => ("mtc1", format!("{}, f{fs}", reg(rt))),
        0x05 => ("dmtc1", format!("{}, f{fs}", reg(rt))),
        0x06 => ("ctc1", format!("{}, fcr{fs}", reg(rt))),
        0x08 => match rt & 3 {
            0 => ("bc1f", simm_hex(word as i16)),
            1 => ("bc1t", simm_hex(word as i16)),
            2 => ("bc1fl", simm_hex(word as i16)),
            _ => ("bc1tl", simm_hex(word as i16)),
        },
        0x10 | 0x11 | 0x14 | 0x15 => {
            let suf = match rs {
                0x10 => "s",
                0x11 => "d",
                0x14 => "w",
                _ => "l",
            };
            let op = match word & 0x3F {
                0x00 => "add",
                0x01 => "sub",
                0x02 => "mul",
                0x03 => "div",
                0x04 => "sqrt",
                0x05 => "abs",
                0x06 => "mov",
                0x07 => "neg",
                0x20 => "cvt.s",
                0x21 => "cvt.d",
                0x24 => "cvt.w",
                0x25 => "cvt.l",
                _ => return ("cop1", format!("0x{word:08X}")),
            };
            ("cop1", format!("{op}.{suf} f{fd}, f{fs}, f{rt}"))
        }
        _ => (".word", format!("0x{word:08X}")),
    }
}

fn decode_rsp_cop2(word: u32) -> (&'static str, String) {
    let rs = (word >> 21) & 31;
    let rt = (word >> 16) & 31;
    let rd = (word >> 11) & 31;
    let e = (word >> 7) & 15;
    if rs & 0x10 != 0 {
        let vd = (word >> 6) & 31;
        let mn = match word & 0x3F {
            0x00 => "vmulf",
            0x01 => "vmulu",
            0x04 => "vmudl",
            0x05 => "vmudm",
            0x06 => "vmudn",
            0x07 => "vmudh",
            0x08 => "vmacf",
            0x09 => "vmacu",
            0x0C => "vmadl",
            0x0D => "vmadm",
            0x0E => "vmadn",
            0x0F => "vmadh",
            0x10 => "vadd",
            0x11 => "vsub",
            0x14 => "vaddc",
            0x15 => "vsubc",
            0x1D => "vsar",
            0x20 => "vlt",
            0x21 => "veq",
            0x22 => "vne",
            0x23 => "vge",
            0x24 => "vcl",
            0x25 => "vch",
            0x26 => "vcr",
            0x27 => "vmrg",
            0x28 => "vand",
            0x29 => "vnand",
            0x2A => "vor",
            0x2B => "vnor",
            0x2C => "vxor",
            0x2D => "vnxor",
            0x30 => "vrcp",
            0x31 => "vrcpl",
            0x32 => "vrcph",
            0x33 => "vmov",
            0x34 => "vrsq",
            0x35 => "vrsql",
            0x36 => "vrsqh",
            0x37 => "vnop",
            _ => "vop",
        };
        return (mn, format!("v{vd}, v{rd}, v{rt}[{}]", rs & 15));
    }
    match rs {
        0x00 => ("mfc2", format!("{}, v{rd}[{e}]", reg(rt))),
        0x02 => ("cfc2", format!("{}, vcr{rd}", reg(rt))),
        0x04 => ("mtc2", format!("{}, v{rd}[{e}]", reg(rt))),
        0x06 => ("ctc2", format!("{}, vcr{rd}", reg(rt))),
        _ => (".word", format!("0x{word:08X}")),
    }
}

/// Decodes one 32-bit big-endian MIPS III or RSP instruction word at `address` into an ABI `Instruction`.
pub fn decode_instruction(word: u32, address: u32, pc: u32, rsp: bool) -> Instruction {
    let op = word >> 26;
    let rs = (word >> 21) & 31;
    let rt = (word >> 16) & 31;
    let imm = word as u16;
    let simm = word as i16;
    let mut reference = None;
    let (mn, ops): (&'static str, String) = match op {
        0x00 => decode_special(word),
        0x01 => {
            let target = branch_target(pc, word, rsp);
            let mn = match rt {
                0x00 => "bltz",
                0x01 => "bgez",
                0x02 if !rsp => "bltzl",
                0x03 if !rsp => "bgezl",
                0x10 => {
                    reference = Some((Reference::Call, target));
                    "bltzal"
                }
                0x11 => {
                    reference = Some((Reference::Call, target));
                    "bgezal"
                }
                0x12 if !rsp => {
                    reference = Some((Reference::Call, target));
                    "bltzall"
                }
                0x13 if !rsp => {
                    reference = Some((Reference::Call, target));
                    "bgezall"
                }
                _ => ".word",
            };
            if mn == ".word" { (mn, format!("0x{word:08X}")) } else { (mn, format!("{}, {}", reg(rs), fmt_addr(target, rsp))) }
        }
        0x02 => {
            let target = jump_target(pc, word, rsp);
            ("j", fmt_addr(target, rsp))
        }
        0x03 => {
            let target = jump_target(pc, word, rsp);
            reference = Some((Reference::Call, target));
            ("jal", fmt_addr(target, rsp))
        }
        0x04 => {
            let target = branch_target(pc, word, rsp);
            if rs == 0 && rt == 0 { ("b", fmt_addr(target, rsp)) } else { ("beq", format!("{}, {}, {}", reg(rs), reg(rt), fmt_addr(target, rsp))) }
        }
        0x05 => ("bne", format!("{}, {}, {}", reg(rs), reg(rt), fmt_addr(branch_target(pc, word, rsp), rsp))),
        0x06 => ("blez", format!("{}, {}", reg(rs), fmt_addr(branch_target(pc, word, rsp), rsp))),
        0x07 => ("bgtz", format!("{}, {}", reg(rs), fmt_addr(branch_target(pc, word, rsp), rsp))),
        0x08 => ("addi", format!("{}, {}, {}", reg(rt), reg(rs), simm_hex(simm))),
        0x09 => ("addiu", format!("{}, {}, {}", reg(rt), reg(rs), simm_hex(simm))),
        0x0A => ("slti", format!("{}, {}, {}", reg(rt), reg(rs), simm_hex(simm))),
        0x0B => ("sltiu", format!("{}, {}, {}", reg(rt), reg(rs), simm_hex(simm))),
        0x0C => ("andi", format!("{}, {}, 0x{imm:04X}", reg(rt), reg(rs))),
        0x0D => ("ori", format!("{}, {}, 0x{imm:04X}", reg(rt), reg(rs))),
        0x0E => ("xori", format!("{}, {}, 0x{imm:04X}", reg(rt), reg(rs))),
        0x0F => ("lui", format!("{}, 0x{imm:04X}", reg(rt))),
        0x10 => decode_cop0(word, rsp),
        0x11 if !rsp => decode_cop1(word),
        0x12 if rsp => decode_rsp_cop2(word),
        0x14 if !rsp => ("beql", format!("{}, {}, {}", reg(rs), reg(rt), fmt_addr(branch_target(pc, word, false), false))),
        0x15 if !rsp => ("bnel", format!("{}, {}, {}", reg(rs), reg(rt), fmt_addr(branch_target(pc, word, false), false))),
        0x16 if !rsp => ("blezl", format!("{}, {}", reg(rs), fmt_addr(branch_target(pc, word, false), false))),
        0x17 if !rsp => ("bgtzl", format!("{}, {}", reg(rs), fmt_addr(branch_target(pc, word, false), false))),
        0x18 if !rsp => ("daddi", format!("{}, {}, {}", reg(rt), reg(rs), simm_hex(simm))),
        0x19 if !rsp => ("daddiu", format!("{}, {}, {}", reg(rt), reg(rs), simm_hex(simm))),
        0x1A | 0x1B | 0x20..=0x27 | 0x30 | 0x34 | 0x37 => {
            let mn = match op {
                0x1A => "ldl",
                0x1B => "ldr",
                0x20 => "lb",
                0x21 => "lh",
                0x22 => "lwl",
                0x23 => "lw",
                0x24 => "lbu",
                0x25 => "lhu",
                0x26 => "lwr",
                0x27 => "lwu",
                0x30 => "ll",
                0x34 => "lld",
                _ => "ld",
            };
            if rs == 0 {
                reference = Some((Reference::Read, simm as i32 as u32));
            }
            (mn, format!("{}, {}({})", reg(rt), simm_hex(simm), reg(rs)))
        }
        0x28..=0x2E | 0x38 | 0x3C | 0x3F => {
            let mn = match op {
                0x28 => "sb",
                0x29 => "sh",
                0x2A => "swl",
                0x2B => "sw",
                0x2C => "sdl",
                0x2D => "sdr",
                0x2E => "swr",
                0x38 => "sc",
                0x3C => "scd",
                _ => "sd",
            };
            if rs == 0 {
                reference = Some((Reference::Write, simm as i32 as u32));
            }
            (mn, format!("{}, {}({})", reg(rt), simm_hex(simm), reg(rs)))
        }
        0x2F if !rsp => ("cache", format!("0x{rt:02X}, {}({})", simm_hex(simm), reg(rs))),
        0x31 if !rsp => ("lwc1", format!("f{rt}, {}({})", simm_hex(simm), reg(rs))),
        0x35 if !rsp => ("ldc1", format!("f{rt}, {}({})", simm_hex(simm), reg(rs))),
        0x39 if !rsp => ("swc1", format!("f{rt}, {}({})", simm_hex(simm), reg(rs))),
        0x3D if !rsp => ("sdc1", format!("f{rt}, {}({})", simm_hex(simm), reg(rs))),
        0x32 if rsp => ("lwc2", format!("v{rt}, {}({})", simm_hex(simm), reg(rs))),
        0x3A if rsp => ("swc2", format!("v{rt}, {}({})", simm_hex(simm), reg(rs))),
        _ => (".word", format!("0x{word:08X}")),
    };
    Instruction { address, bytes: word.to_be_bytes().to_vec(), mnemonic: mn.into(), operands: ops, reference }
}
