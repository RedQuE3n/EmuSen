//! PS2 hardware unit descriptors, register reads, and masked register writes for CPUs and units.

use emusen_native::core::{UNIT_FIRST_ID, Unit, status};

use crate::debugger::{EE, IOP, VU0, VU1};
use crate::dmac;
use crate::ee::cop0;
use crate::gif;
use crate::gs::{self, HostInterface, privileged};
use crate::machine::Machine;
use crate::sif;
use crate::spu2::regs as spu_regs;
use crate::vif;

pub const UNIT_GS: u32 = UNIT_FIRST_ID;
pub const UNIT_DMAC: u32 = UNIT_FIRST_ID + 1;
pub const UNIT_VIF: u32 = UNIT_FIRST_ID + 2;
pub const UNIT_GIF: u32 = UNIT_FIRST_ID + 3;
pub const UNIT_INTC: u32 = UNIT_FIRST_ID + 4;
pub const UNIT_TIMERS: u32 = UNIT_FIRST_ID + 5;
pub const UNIT_SPU2: u32 = UNIT_FIRST_ID + 6;
pub const UNIT_IPU: u32 = UNIT_FIRST_ID + 7;
pub const UNIT_SIF: u32 = UNIT_FIRST_ID + 8;

const GS_PRIV_REGS: [(&str, u32); 12] = [
    ("PMODE", privileged::PMODE),
    ("SMODE1", privileged::SMODE1),
    ("SMODE2", privileged::SMODE2),
    ("DISPFB1", privileged::DISPFB1),
    ("DISPLAY1", privileged::DISPLAY1),
    ("DISPFB2", privileged::DISPFB2),
    ("DISPLAY2", privileged::DISPLAY2),
    ("BGCOLOR", privileged::BGCOLOR),
    ("CSR", privileged::CSR),
    ("IMR", privileged::IMR),
    ("BUSDIR", privileged::BUSDIR),
    ("SIGLBLID", privileged::SIGLBLID),
];

const GS_GEN_REGS: [(&str, u8); 6] = [
    ("PRIM", gs::reg::PRIM),
    ("FRAME_1", gs::reg::FRAME_1),
    ("ZBUF_1", gs::reg::ZBUF_1),
    ("SCISSOR_1", gs::reg::SCISSOR_1),
    ("TEST_1", gs::reg::TEST_1),
    ("ALPHA_1", gs::reg::ALPHA_1),
];

fn reg_list(items: &[(&str, u32)]) -> Vec<(String, u32)> {
    items.iter().map(|&(n, b)| (n.to_string(), b)).collect()
}

fn mask_bits(value: u64, bits: u32) -> u64 {
    if bits >= 64 { value } else { value & ((1u64 << bits) - 1) }
}

/// Hardware units published in machine info matching Platform/systems/src/mmio.rs PS2 conventions.
pub fn units() -> Vec<Unit> {
    let mut gs_regs: Vec<(String, u32)> = GS_PRIV_REGS.iter().map(|&(n, _)| (n.to_string(), 64)).collect();
    gs_regs.extend(GS_GEN_REGS.iter().map(|&(n, _)| (n.to_string(), 64)));

    let mut dmac_regs = reg_list(&[
        ("D_CTRL", 32), ("D_STAT", 32), ("D_PCR", 32), ("D_SQWC", 32),
        ("D_RBSR", 32), ("D_RBOR", 32), ("D_STADR", 32), ("D_ENABLER", 32),
    ]);
    for c in 0..3 {
        dmac_regs.push((format!("D{c}_CHCR"), 32));
        dmac_regs.push((format!("D{c}_MADR"), 32));
        dmac_regs.push((format!("D{c}_QWC"), 16));
    }
    for c in 3..dmac::CHANNELS {
        dmac_regs.push((format!("D{c}_CHCR"), 32));
    }

    let vif_regs = reg_list(&[
        ("VIF0_STAT", 32), ("VIF0_ERR", 3), ("VIF0_MARK", 16), ("VIF0_CYCLE", 32),
        ("VIF0_MODE", 2), ("VIF0_NUM", 8), ("VIF0_CODE", 32), ("VIF0_ITOPS", 10), ("VIF0_ITOP", 10),
        ("VIF1_STAT", 32), ("VIF1_ERR", 3), ("VIF1_MARK", 16), ("VIF1_CYCLE", 32),
        ("VIF1_MODE", 2), ("VIF1_NUM", 8), ("VIF1_CODE", 32), ("VIF1_ITOPS", 10), ("VIF1_ITOP", 10),
        ("VIF1_BASE", 10), ("VIF1_OFST", 10), ("VIF1_TOPS", 10), ("VIF1_TOP", 10),
    ]);

    let gif_regs = reg_list(&[
        ("GIF_STAT", 32), ("GIF_MODE", 32), ("GIF_TAG0", 32), ("GIF_TAG1", 32),
        ("GIF_TAG2", 32), ("GIF_TAG3", 32), ("GIF_CNT", 32), ("GIF_P3CNT", 32), ("GIF_P3TAG", 32),
    ]);

    let intc_regs = reg_list(&[("INTC_STAT", 15), ("INTC_MASK", 15)]);

    let mut timer_regs = Vec::with_capacity(14);
    for n in 0..4 {
        timer_regs.push((format!("T{n}_COUNT"), 16));
        timer_regs.push((format!("T{n}_MODE"), 12));
        timer_regs.push((format!("T{n}_COMP"), 16));
        if n < 2 {
            timer_regs.push((format!("T{n}_HOLD"), 16));
        }
    }

    let mut spu2_regs = Vec::with_capacity(23);
    for c in 0..2 {
        spu2_regs.extend(reg_list(&[
            ("ATTR", 16), ("STATX", 16), ("MMIX", 16), ("PMON", 24),
            ("NON", 24), ("ENDX", 24), ("TSA", 20), ("IRQA", 20),
            ("MVOLL", 16), ("MVOLR", 16), ("ADMA", 16),
        ]).into_iter().map(|(n, b)| (format!("C{c}_{n}"), b)));
    }
    spu2_regs.push(("IRQ_INFO".into(), 16));

    let ipu_regs = reg_list(&[("IPU_CTRL", 32), ("IPU_BP", 32), ("IPU_TOP", 64)]);
    let sif_regs = reg_list(&[
        ("SIF_MSCOM", 32), ("SIF_SMCOM", 32), ("SIF_MSFLG", 32), ("SIF_SMFLG", 32),
        ("SIF_CTRL_EE", 32), ("SIF_CTRL_IOP", 32), ("SIF_BD6", 32),
    ]);

    vec![
        Unit { id: UNIT_GS, name: "GS".into(), kind: "video".into(), registers: gs_regs },
        Unit { id: UNIT_DMAC, name: "DMAC".into(), kind: "dma".into(), registers: dmac_regs },
        Unit { id: UNIT_VIF, name: "VIF".into(), kind: "coprocessor".into(), registers: vif_regs },
        Unit { id: UNIT_GIF, name: "GIF".into(), kind: "video".into(), registers: gif_regs },
        Unit { id: UNIT_INTC, name: "INTC".into(), kind: "interrupt".into(), registers: intc_regs },
        Unit { id: UNIT_TIMERS, name: "Timers".into(), kind: "timer".into(), registers: timer_regs },
        Unit { id: UNIT_SPU2, name: "SPU2".into(), kind: "audio".into(), registers: spu2_regs },
        Unit { id: UNIT_IPU, name: "IPU".into(), kind: "video".into(), registers: ipu_regs },
        Unit { id: UNIT_SIF, name: "SIF".into(), kind: "bus".into(), registers: sif_regs },
    ]
}

fn read_vif_regs(v: &vif::Vif, include_double_buf: bool) -> Vec<i64> {
    let mut out = vec![
        v.read(vif::reg::STAT) as i64,
        v.err as i64,
        v.mark as i64,
        v.cycle as i64,
        v.read(vif::reg::MODE) as i64,
        v.read(vif::reg::NUM) as i64,
        v.code as i64,
        v.itops as i64,
        v.itop as i64,
    ];
    if include_double_buf {
        out.extend([v.base, v.ofst, v.tops, v.top].map(|x| x as i64));
    }
    out
}

fn read_spu2_core(spu: &crate::spu2::Spu2, c: usize) -> [i64; 11] {
    let core = &spu.cores[c];
    let base = (c as u32) * spu_regs::CORE_STRIDE;
    let r24 = |off: u32| (spu.read16(base + off) as u32) | ((spu.read16(base + off + 2) as u32 & 0xFF) << 16);
    [
        core.attr() as i64,
        core.status() as i64,
        spu.read16(base + spu_regs::MMIX) as i64,
        r24(spu_regs::PMON) as i64,
        r24(spu_regs::NON) as i64,
        (core.endx & 0xFF_FFFF) as i64,
        core.tsa as i64,
        core.irq_address() as i64,
        core.vol[spu_regs::vol::MVOL] as i64,
        core.vol[spu_regs::vol::MVOL + 1] as i64,
        spu.read16(base + spu_regs::ADMA) as i64,
    ]
}

/// Reads register values for hardware unit `id` (>= 256) in `units()` order.
pub fn unit_registers(m: &Machine, id: u32) -> Option<Vec<i64>> {
    let b = &m.sys.board;
    match id {
        UNIT_GS => {
            let mut v = Vec::with_capacity(GS_PRIV_REGS.len() + GS_GEN_REGS.len());
            for &(_, ga) in &GS_PRIV_REGS {
                let val = match ga {
                    privileged::CSR => b.gs.csr(),
                    privileged::SIGLBLID => b.gs.siglblid(),
                    _ => b.gs.privileged_register(ga),
                };
                v.push(val as i64);
            }
            for &(_, r) in &GS_GEN_REGS {
                v.push(b.gs.register(r) as i64);
            }
            Some(v)
        }
        UNIT_DMAC => {
            let d = &b.dmac;
            let mut v = vec![d.ctrl, d.stat, d.pcr, d.sqwc, d.rbsr, d.rbor, d.stadr, d.enable]
                .into_iter()
                .map(|x| x as i64)
                .collect::<Vec<_>>();
            for c in 0..3 {
                v.extend([d.ch[c].chcr as i64, d.ch[c].madr as i64, (d.ch[c].qwc & 0xFFFF) as i64]);
            }
            for c in 3..dmac::CHANNELS {
                v.push(d.ch[c].chcr as i64);
            }
            Some(v)
        }
        UNIT_VIF => {
            let mut v = read_vif_regs(&b.vif[0], false);
            v.extend(read_vif_regs(&b.vif[1], true));
            Some(v)
        }
        UNIT_GIF => {
            let rev = b.gs.reversed();
            let stat = b.gif.status(b.now, rev);
            let mode = (stat & 1) | (stat & 4);
            Some(vec![
                stat as i64,
                mode as i64,
                b.gif.read(gif::reg::TAG0, b.now, rev) as i64,
                b.gif.read(gif::reg::TAG1, b.now, rev) as i64,
                b.gif.read(gif::reg::TAG2, b.now, rev) as i64,
                b.gif.read(gif::reg::TAG3, b.now, rev) as i64,
                b.gif.read(gif::reg::CNT, b.now, rev) as i64,
                b.gif.read(gif::reg::P3CNT, b.now, rev) as i64,
                b.gif.read(gif::reg::P3TAG, b.now, rev) as i64,
            ])
        }
        UNIT_INTC => Some(vec![b.intc.stat as i64, b.intc.mask as i64]),
        UNIT_TIMERS => {
            let mut v = Vec::with_capacity(14);
            for n in 0..4 {
                let mut t = b.timers[n].clone();
                t.sync(b.now);
                v.push(t.count as i64);
                v.push((t.mode & 0xFFF) as i64);
                v.push(t.comp as i64);
                if n < 2 {
                    v.push(t.hold as i64);
                }
            }
            Some(v)
        }
        UNIT_SPU2 => {
            let spu = &b.iop.bus.spu2;
            let mut v = Vec::with_capacity(23);
            v.extend(read_spu2_core(spu, 0));
            v.extend(read_spu2_core(spu, 1));
            v.push(spu.read16(0x7C2) as i64);
            Some(v)
        }
        UNIT_IPU => Some(vec![b.ipu.read_ctrl() as i64, b.ipu.read_bp() as i64, b.ipu.read_top() as i64]),
        UNIT_SIF => {
            let s = &b.iop.bus.sif;
            Some(vec![s.mscom as i64, s.smcom as i64, s.msflg as i64, s.smflg as i64, sif::CTRL_EE as i64, sif::CTRL_IOP as i64, s.bd6 as i64])
        }
        _ => None,
    }
}

fn set_ee_register(m: &mut Machine, index: u32, value: u64) -> Result<(), i32> {
    let e = &mut m.sys.ee;
    match index {
        0 | 1 => Err(status::READ_ONLY),
        2..=63 => {
            let r = (index / 2) as usize;
            let q = e.gpr[r];
            e.gpr[r] = if index & 1 == 0 { (q & !0xFFFF_FFFF_FFFF_FFFFu128) | u128::from(value) } else { (q & 0xFFFF_FFFF_FFFF_FFFFu128) | (u128::from(value) << 64) };
            Ok(())
        }
        64 => {
            e.set_pc_debug(value as u32);
            Ok(())
        }
        65 => {
            e.hi = (e.hi & !0xFFFF_FFFF_FFFF_FFFFu128) | u128::from(value);
            Ok(())
        }
        66 => {
            e.hi = (e.hi & 0xFFFF_FFFF_FFFF_FFFFu128) | (u128::from(value) << 64);
            Ok(())
        }
        67 => {
            e.lo = (e.lo & !0xFFFF_FFFF_FFFF_FFFFu128) | u128::from(value);
            Ok(())
        }
        68 => {
            e.lo = (e.lo & 0xFFFF_FFFF_FFFF_FFFFu128) | (u128::from(value) << 64);
            Ok(())
        }
        69 => {
            e.sa = u64::from(value as u32);
            Ok(())
        }
        70..=101 => {
            let c = (index - 70) as usize;
            if cop0::writable(c) == 0 {
                return Err(status::READ_ONLY);
            }
            e.write_cop0(c, value as u32);
            Ok(())
        }
        102 => {
            e.debug[0] = (value as u32) & cop0::debug::writable(0);
            Ok(())
        }
        103..=108 => {
            let slot = (index - 101) as usize;
            e.debug[slot] = (value as u32) & cop0::debug::writable(slot);
            Ok(())
        }
        109 => {
            e.pccr = (value as u32) & cop0::perf::WRITABLE;
            Ok(())
        }
        110 | 111 => {
            e.pcr[(index - 110) as usize] = value as u32;
            Ok(())
        }
        112..=143 => {
            e.fpr[(index - 112) as usize] = value as u32;
            Ok(())
        }
        144 => {
            e.acc = value as u32;
            Ok(())
        }
        145 => {
            e.fcr31 = crate::ee::fpu::FCR31_FIXED | ((value as u32) & crate::ee::fpu::FCR31_WRITABLE);
            Ok(())
        }
        146..=149 => Err(status::READ_ONLY),
        _ => Err(status::NOT_SUPPORTED),
    }
}

fn set_iop_register(m: &mut Machine, index: u32, value: u64) -> Result<(), i32> {
    let r = &mut m.sys.board.iop.cpu.regs;
    let v = value as u32;
    match index {
        0 => Err(status::READ_ONLY),
        1..=31 => {
            r.r[index as usize] = v;
            Ok(())
        }
        32 => {
            r.hi = v;
            Ok(())
        }
        33 => {
            r.lo = v;
            Ok(())
        }
        34 => {
            r.pc = v;
            r.branch = Default::default();
            Ok(())
        }
        35 => {
            r.sr = v;
            Ok(())
        }
        36 => {
            r.cause = v;
            Ok(())
        }
        37 => {
            r.epc = v;
            Ok(())
        }
        38 => {
            r.bad_vaddr = v;
            Ok(())
        }
        39 => {
            r.tar = v;
            Ok(())
        }
        40 => {
            r.dcic = v;
            Ok(())
        }
        41 => {
            r.bpc = v;
            Ok(())
        }
        42 => {
            r.bda = v;
            Ok(())
        }
        43 => {
            r.bpcm = v;
            Ok(())
        }
        44 => {
            r.bdam = v;
            Ok(())
        }
        45 | 46 => Err(status::READ_ONLY),
        _ => Err(status::NOT_SUPPORTED),
    }
}

fn set_vu_register(m: &mut Machine, unit: usize, index: u32, value: u64) -> Result<(), i32> {
    let vpu = &mut m.sys.board.vpu;
    let (u, micro): (&mut crate::vu::Vu, &mut dyn crate::vu::micro::Micro) = if unit == 0 {
        (&mut vpu.units.vu0, &mut *vpu.micro0)
    } else {
        (&mut vpu.units.vu1, &mut *vpu.micro1)
    };
    match index {
        0..=3 => Err(status::READ_ONLY),
        4..=127 => {
            let n = (index / 4) as usize;
            let lane = (index % 4) as usize;
            let mut vf = u.vf(n);
            vf[lane] = value as u32;
            u.set_vf(n, vf);
            Ok(())
        }
        128..=131 => {
            u.acc[(index - 128) as usize] = value as u32;
            Ok(())
        }
        132 => Err(status::READ_ONLY),
        133..=147 => {
            u.set_vi((index - 132) as usize, value as u16);
            Ok(())
        }
        148 => {
            u.i = value as u32;
            Ok(())
        }
        149 => {
            u.q = value as u32;
            Ok(())
        }
        150 => {
            u.p = value as u32;
            Ok(())
        }
        151 => {
            u.r = mask_bits(value, 23) as u32;
            Ok(())
        }
        152 => {
            u.status = mask_bits(value, 12) as u32;
            Ok(())
        }
        153 => {
            u.mac = mask_bits(value, 16) as u32;
            Ok(())
        }
        154 => {
            u.clip = mask_bits(value, 24) as u32;
            Ok(())
        }
        155 => {
            u.tpc = value as u16;
            Ok(())
        }
        156 => {
            let bits = if unit == 0 { 12 } else { 14 };
            let byte_addr = mask_bits(value, bits) as u32;
            micro.set_pc((byte_addr >> 3) as u16);
            Ok(())
        }
        _ => Err(status::NOT_SUPPORTED),
    }
}

fn set_gs_register(m: &mut Machine, index: u32, value: u64) -> Result<(), i32> {
    let idx = index as usize;
    if idx < GS_PRIV_REGS.len() {
        let ga = GS_PRIV_REGS[idx].1;
        let b = &mut m.sys.board;
        b.gs.write_privileged(privileged::address(ga), 8, value);
        if b.pcrtc.written(b.now, &b.gs) {
            b.iop.bus.blank = b.pcrtc.timing;
        }
        b.pcrtc_next = None;
        b.sync_gs();
        b.reschedule();
        (m.sys.ee.int0, m.sys.ee.int1, m.sys.ee.cpcond0) = m.sys.board.lines();
        return Ok(());
    }
    if idx < GS_PRIV_REGS.len() + GS_GEN_REGS.len() {
        return Err(status::READ_ONLY);
    }
    Err(status::NOT_SUPPORTED)
}

fn set_dmac_register(m: &mut Machine, index: u32, value: u64) -> Result<(), i32> {
    let d = &mut m.sys.board.dmac;
    let v = value as u32;
    match index {
        0 => d.ctrl = v,
        1 => d.stat = v,
        2 => d.pcr = v,
        3 => d.sqwc = v,
        4 => d.rbsr = v,
        5 => d.rbor = v,
        6 => d.stadr = v,
        7 => return Err(status::READ_ONLY),
        8..=16 => {
            let c = ((index - 8) / 3) as usize;
            match (index - 8) % 3 {
                0 => d.ch[c].chcr = v & dmac::chcr::BITS,
                1 => d.ch[c].madr = v,
                _ => d.ch[c].qwc = mask_bits(value, 16) as u32,
            }
        }
        17..=23 => {
            let c = (index - 14) as usize;
            d.ch[c].chcr = v & dmac::chcr::BITS;
        }
        _ => return Err(status::NOT_SUPPORTED),
    }
    let now = m.sys.board.now;
    m.sys.board.dmac.wake(now);
    m.sys.board.reschedule();
    (m.sys.ee.int0, m.sys.ee.int1, m.sys.ee.cpcond0) = m.sys.board.lines();
    Ok(())
}

fn set_vif_register(m: &mut Machine, index: u32, value: u64) -> Result<(), i32> {
    let (u, local) = if index < 9 { (0, index) } else if index < 22 { (1, index - 9) } else { return Err(status::NOT_SUPPORTED) };
    let v = &mut m.sys.board.vif[u];
    match local {
        0 | 4 | 5 | 6 | 7 | 8 | 11 | 12 => Err(status::READ_ONLY),
        1 => {
            v.err = mask_bits(value, 3) as u32;
            Ok(())
        }
        2 => {
            v.mark = mask_bits(value, 16) as u32;
            Ok(())
        }
        3 => {
            v.cycle = value as u32;
            Ok(())
        }
        9 => {
            v.base = mask_bits(value, 10) as u32;
            Ok(())
        }
        10 => {
            v.ofst = mask_bits(value, 10) as u32;
            Ok(())
        }
        _ => Err(status::NOT_SUPPORTED),
    }
}

fn set_spu2_register(m: &mut Machine, index: u32, value: u64) -> Result<(), i32> {
    if index == 22 {
        return Err(status::READ_ONLY);
    }
    if index > 22 {
        return Err(status::NOT_SUPPORTED);
    }
    let (c, local) = ((index / 11) as usize, index % 11);
    let spu = &mut m.sys.board.iop.bus.spu2;
    let base = (c as u32) * spu_regs::CORE_STRIDE;
    match local {
        1 | 5 => Err(status::READ_ONLY),
        0 => {
            spu.write16(base + spu_regs::ATTR, value as u16);
            Ok(())
        }
        2 => {
            spu.write16(base + spu_regs::MMIX, value as u16);
            Ok(())
        }
        3 => {
            let v = mask_bits(value, 24) as u32;
            spu.write16(base + spu_regs::PMON, v as u16);
            spu.write16(base + spu_regs::PMON + 2, (v >> 16) as u16);
            Ok(())
        }
        4 => {
            let v = mask_bits(value, 24) as u32;
            spu.write16(base + spu_regs::NON, v as u16);
            spu.write16(base + spu_regs::NON + 2, (v >> 16) as u16);
            Ok(())
        }
        6 => {
            spu.cores[c].tsa = mask_bits(value, 20) as u32;
            Ok(())
        }
        7 => {
            let v = mask_bits(value, 20) as u32;
            spu.write16(base + spu_regs::IRQAH, (v >> 16) as u16);
            spu.write16(base + spu_regs::IRQAL, v as u16);
            Ok(())
        }
        8 => {
            spu.cores[c].vol[spu_regs::vol::MVOL] = value as u16;
            Ok(())
        }
        9 => {
            spu.cores[c].vol[spu_regs::vol::MVOL + 1] = value as u16;
            Ok(())
        }
        10 => {
            spu.write16(base + spu_regs::ADMA, value as u16);
            Ok(())
        }
        _ => Err(status::NOT_SUPPORTED),
    }
}

fn set_timer_register(m: &mut Machine, index: u32, value: u64) -> Result<(), i32> {
    let map: [(usize, u32); 14] = [
        (0, 0), (0, 1), (0, 2), (0, 3),
        (1, 0), (1, 1), (1, 2), (1, 3),
        (2, 0), (2, 1), (2, 2),
        (3, 0), (3, 1), (3, 2),
    ];
    let &(n, field) = map.get(index as usize).ok_or(status::NOT_SUPPORTED)?;
    let b = &mut m.sys.board;
    let now = b.now;
    b.sync_timer(n, now);
    let (h, v) = (b.pcrtc.timing.h(now), b.pcrtc.timing.v(now));
    let t = &mut b.timers[n];
    match field {
        0 => t.count = value as u16,
        1 => {
            t.mode = mask_bits(value, 12) as u32;
            t.gate_high = t.gate_of(h, v);
        }
        2 => t.comp = value as u16,
        _ => t.hold = value as u16,
    }
    b.timers_changed();
    b.reschedule();
    (m.sys.ee.int0, m.sys.ee.int1, m.sys.ee.cpcond0) = m.sys.board.lines();
    Ok(())
}

/// Writes register `index` of processor (0..=3) or hardware unit (>= 256), enforcing read-only and bit width.
pub fn set_register(m: &mut Machine, processor: u32, index: u32, value: u64) -> Result<(), i32> {
    match processor {
        EE => set_ee_register(m, index, value),
        IOP => set_iop_register(m, index, value),
        VU0 => set_vu_register(m, 0, index, value),
        VU1 => set_vu_register(m, 1, index, value),
        UNIT_GS => set_gs_register(m, index, value),
        UNIT_DMAC => set_dmac_register(m, index, value),
        UNIT_VIF => set_vif_register(m, index, value),
        UNIT_GIF => match index {
            0 | 2..=8 => Err(status::READ_ONLY),
            1 => {
                m.sys.board.gif.write(gif::reg::MODE, value as u32);
                Ok(())
            }
            _ => Err(status::NOT_SUPPORTED),
        },
        UNIT_INTC => match index {
            0 => {
                m.sys.board.intc.stat = mask_bits(value, 15) as u32;
                m.sys.ee.int0 = m.sys.board.intc.int0();
                Ok(())
            }
            1 => {
                m.sys.board.intc.mask = mask_bits(value, 15) as u32;
                m.sys.ee.int0 = m.sys.board.intc.int0();
                Ok(())
            }
            _ => Err(status::NOT_SUPPORTED),
        },
        UNIT_TIMERS => set_timer_register(m, index, value),
        UNIT_SPU2 => set_spu2_register(m, index, value),
        UNIT_IPU => match index {
            0 => {
                m.sys.board.ipu.write_ctrl(value as u32);
                Ok(())
            }
            1 | 2 => Err(status::READ_ONLY),
            _ => Err(status::NOT_SUPPORTED),
        },
        UNIT_SIF => {
            let s = &mut m.sys.board.iop.bus.sif;
            let v = value as u32;
            match index {
                0 => s.mscom = v,
                1 => s.smcom = v,
                2 => s.msflg = v,
                3 => s.smflg = v,
                4 | 5 => return Err(status::READ_ONLY),
                6 => s.bd6 = v,
                _ => return Err(status::NOT_SUPPORTED),
            }
            Ok(())
        }
        _ => Err(status::NOT_SUPPORTED),
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::debugger::tests::machine;

    #[test]
    fn ps2_hardware_units_match_mmio_conventions_and_register_counts() {
        let m = machine(true);
        let all = units();
        let names: Vec<&str> = all.iter().map(|u| u.name.as_str()).collect();
        assert_eq!(names, ["GS", "DMAC", "VIF", "GIF", "INTC", "Timers", "SPU2", "IPU", "SIF"]);
        for u in &all {
            let vals = unit_registers(&m, u.id).expect("every advertised unit reads");
            assert_eq!(vals.len(), u.registers.len(), "unit {} register count", u.name);
            assert!(u.registers.iter().all(|r| r.1 <= 64));
        }
        let has = |unit: &str, reg: &str| {
            all.iter()
                .find(|u| u.name == unit)
                .is_some_and(|u| u.registers.iter().any(|r| r.0 == reg))
        };
        for (unit, reg) in [
            ("GS", "PMODE"),
            ("GS", "SMODE2"),
            ("GS", "CSR"),
            ("DMAC", "D_CTRL"),
            ("INTC", "INTC_STAT"),
            ("INTC", "INTC_MASK"),
            ("GIF", "GIF_STAT"),
            ("VIF", "VIF1_STAT"),
        ] {
            assert!(has(unit, reg), "missing {unit}.{reg}");
        }
        assert!(unit_registers(&m, 999).is_none());
    }

    #[test]
    fn debug_set_register_enforces_masks_read_only_and_invalid_targets() {
        let mut m = machine(true);
        assert_eq!(set_register(&mut m, EE, 0, 1), Err(status::READ_ONLY));
        assert_eq!(set_register(&mut m, EE, 1, 1), Err(status::READ_ONLY));
        set_register(&mut m, EE, 2, 0x1122_3344_5566_7788).unwrap();
        set_register(&mut m, EE, 3, 0x99AA_BBCC_DDEE_FF00).unwrap();
        assert_eq!(m.sys.ee.gpr[1], 0x99AA_BBCC_DDEE_FF00_1122_3344_5566_7788);
        set_register(&mut m, EE, 64, 0x0010_0100).unwrap();
        assert_eq!(m.sys.ee.pc, 0x0010_0100);
        set_register(&mut m, EE, 69, 0x1_0000_0048).unwrap();
        assert_eq!(m.sys.ee.sa, 0x48);
        assert_eq!(set_register(&mut m, EE, 85, 0x1234), Err(status::READ_ONLY));
        assert_eq!(set_register(&mut m, EE, 146, 0), Err(status::READ_ONLY));

        assert_eq!(set_register(&mut m, IOP, 0, 1), Err(status::READ_ONLY));
        set_register(&mut m, IOP, 4, 0xDEAD_BEEF).unwrap();
        assert_eq!(m.sys.board.iop.cpu.regs.r[4], 0xDEAD_BEEF);
        assert_eq!(set_register(&mut m, IOP, 46, 0), Err(status::READ_ONLY));

        assert_eq!(set_register(&mut m, VU1, 0, 1), Err(status::READ_ONLY));
        assert_eq!(set_register(&mut m, VU1, 132, 1), Err(status::READ_ONLY));
        set_register(&mut m, VU1, 133, 0x1_2345).unwrap();
        assert_eq!(m.sys.board.vpu.units.vu1.vi(1), 0x2345);
        set_register(&mut m, VU1, 155, 0x1234).unwrap();
        assert_eq!(m.sys.board.vpu.units.vu1.tpc, 0x1234);
        set_register(&mut m, VU1, 156, 0x18).unwrap();
        assert_eq!(m.debug_pc(VU1), Some(0x18));

        set_register(&mut m, UNIT_GS, 0, 0x1234).unwrap();
        assert_eq!(unit_registers(&m, UNIT_GS).unwrap()[0], 0x1234);
        assert_eq!(set_register(&mut m, UNIT_GS, 12, 1), Err(status::READ_ONLY));

        set_register(&mut m, UNIT_DMAC, 0, 0x55AA).unwrap();
        assert_eq!(m.sys.board.dmac.ctrl, 0x55AA);
        assert_eq!(set_register(&mut m, UNIT_DMAC, 7, 1), Err(status::READ_ONLY));

        set_register(&mut m, UNIT_VIF, 1, 0xFF).unwrap();
        assert_eq!(m.sys.board.vif[0].err, 0x7);
        assert_eq!(set_register(&mut m, UNIT_VIF, 9, 1), Err(status::READ_ONLY));

        assert_eq!(set_register(&mut m, UNIT_GIF, 0, 1), Err(status::READ_ONLY));
        set_register(&mut m, UNIT_GIF, 1, 5).unwrap();

        set_register(&mut m, UNIT_INTC, 0, 0xFFFF_FFFF).unwrap();
        set_register(&mut m, UNIT_INTC, 1, 0x0000_0004).unwrap();
        assert_eq!((m.sys.board.intc.stat, m.sys.board.intc.mask, m.sys.ee.int0), (0x7FFF, 4, true));

        set_register(&mut m, UNIT_TIMERS, 1, 0xFFFF).unwrap();
        assert_eq!(m.sys.board.timers[0].mode, 0xFFF);

        set_register(&mut m, UNIT_SPU2, 6, 0xFF_FFFF).unwrap();
        assert_eq!(m.sys.board.iop.bus.spu2.cores[0].tsa, 0xF_FFFF);
        assert_eq!(set_register(&mut m, UNIT_SPU2, 1, 1), Err(status::READ_ONLY));
        assert_eq!(set_register(&mut m, UNIT_SPU2, 22, 1), Err(status::READ_ONLY));

        assert_eq!(set_register(&mut m, UNIT_IPU, 1, 1), Err(status::READ_ONLY));
        set_register(&mut m, UNIT_SIF, 0, 0xCAFE_BABE).unwrap();
        assert_eq!(m.sys.board.iop.bus.sif.mscom, 0xCAFE_BABE);
        assert_eq!(set_register(&mut m, UNIT_SIF, 4, 1), Err(status::READ_ONLY));

        assert_eq!(set_register(&mut m, 99, 0, 0), Err(status::NOT_SUPPORTED));
        assert_eq!(set_register(&mut m, UNIT_INTC, 99, 0), Err(status::NOT_SUPPORTED));
    }

    #[test]
    fn ee_cop0_debug_fcr31_masks_and_vu_jit_pc_sync() {
        let mut m = machine(true);
        m.sys.ee.cop0[cop0::RANDOM] = 12;
        set_register(&mut m, EE, 76, 3).unwrap();
        assert_eq!((m.sys.ee.cop0[cop0::WIRED], m.sys.ee.cop0[cop0::RANDOM]), (3, 47));

        m.sys.ee.cop0[cop0::CAUSE] |= 1 << 15;
        set_register(&mut m, EE, 81, 0x1234).unwrap();
        assert_eq!((m.sys.ee.cop0[cop0::COMPARE], m.sys.ee.cop0[cop0::CAUSE] & (1 << 15)), (0x1234, 0));

        set_register(&mut m, EE, 86, u64::MAX).unwrap();
        assert_eq!(m.sys.ee.cop0[cop0::CONFIG] & cop0::config::SIZES, cop0::config::SIZES);

        set_register(&mut m, EE, 102, u64::MAX).unwrap();
        assert_eq!(m.sys.ee.debug[0], cop0::debug::writable(0));
        set_register(&mut m, EE, 103, u64::MAX).unwrap();
        assert_eq!(m.sys.ee.debug[2], cop0::debug::writable(2));
        set_register(&mut m, EE, 109, u64::MAX).unwrap();
        assert_eq!(m.sys.ee.pccr, cop0::perf::WRITABLE);
        set_register(&mut m, EE, 145, u64::MAX).unwrap();
        assert_eq!(m.sys.ee.fcr31, crate::ee::fpu::FCR31_FIXED | crate::ee::fpu::FCR31_WRITABLE);

        let alt = "nop | iaddiu vi2, vi2, 0x1\nnop | b -0x1\nnop | move vf0, vf0";
        for (i, p) in emusen_mips::vu::assemble(alt).unwrap().iter().enumerate() {
            let off = 0x40 + 8 * i;
            m.sys.board.vpu.units.vu1.micro[off..off + 8].copy_from_slice(&p.to_le_bytes());
        }
        m.sys.board.vpu.set_tier(1, Some(crate::vu::jit::Settings::default()));
        m.advance();
        assert_eq!(m.sys.board.vpu.units.vu1.vi(2), 0);
        set_register(&mut m, VU1, 156, 0x40).unwrap();
        assert_eq!(m.debug_pc(VU1), Some(0x40));
        m.advance();
        assert_ne!(m.sys.board.vpu.units.vu1.vi(2), 0);
    }

    #[test]
    fn unit_timers_gs_and_dmac_sync_clocks_pcrtc_and_irq_lines() {
        let mut m = machine(false);
        set_register(&mut m, UNIT_TIMERS, 1, 0x0080).unwrap();
        m.advance();
        let mut expected = m.sys.board.timers[0].clone();
        expected.sync(m.sys.board.now);
        assert_eq!(unit_registers(&m, UNIT_TIMERS).unwrap()[0], expected.count as i64);

        let now = m.sys.board.now;
        set_register(&mut m, UNIT_TIMERS, 0, 0x0025).unwrap();
        assert_eq!((m.sys.board.timers[0].synced, m.sys.board.timers[0].count), (now, 0x0025));

        set_register(&mut m, UNIT_GS, 0, 0x0001).unwrap();
        assert!(m.sys.board.pcrtc_next.is_some());
        set_register(&mut m, UNIT_INTC, 1, 1).unwrap();
        set_register(&mut m, UNIT_GS, 10, 0).unwrap();
        set_register(&mut m, UNIT_GS, 9, 1).unwrap();
        assert!(m.sys.ee.int0);

        assert!(!m.sys.ee.int1);
        set_register(&mut m, UNIT_DMAC, 1, 0x0001_0001).unwrap();
        assert!(m.sys.ee.int1);
    }
}
