//! The verifier: an interpreter run beside the blocks, stepped after every instruction they run and compared. C#'s `VerifyBlockStep`,
//! made stronger; the verifier's shape is `emusen-jit`'s, the machine and its comparison are here. See Mars_Native.md §5.8.

use emusen_jit::verify::{Reference, Verifier};

use crate::cpu::Cpu;
use crate::face::{Byte, Cycle, ExecutionFace};
use crate::memory::bus::MemoryBus;

/// The interpreter's machine, a step behind or level with the one the blocks run.
pub struct Interpreter {
    pub cpu: Cpu,
    pub bus: MemoryBus,
    pub face: ExecutionFace,
}

/// The interpreter beside the blocks, and the steps it has taken.
pub type Shadow = Verifier<Interpreter>;

pub fn of(cpu: &Cpu, bus: &MemoryBus, face: ExecutionFace) -> Box<Shadow> {
    Box::new(Verifier::new(Interpreter { cpu: cpu.clone(), bus: bus.clone(), face }))
}

impl Interpreter {
    /// The idle loop, which both run by the same code, from the same state.
    pub fn idle(&mut self, cap_at: i64, rsp_whole: bool) -> bool {
        match self.face {
            ExecutionFace::Cycle => self.cpu.try_idle_in::<Cycle>(&mut self.bus, cap_at, rsp_whole),
            ExecutionFace::Byte => self.cpu.try_idle_in::<Byte>(&mut self.bus, cap_at, rsp_whole),
        }
    }
}

impl Reference for Interpreter {
    type Subject<'a> = (&'a Cpu, &'a MemoryBus);

    fn step(&mut self) {
        match self.face {
            ExecutionFace::Cycle => self.cpu.step_in::<Cycle, false>(&mut self.bus),
            ExecutionFace::Byte => self.cpu.step_in::<Byte, false>(&mut self.bus),
        }
    }

    /// Everything a step can change but RDRAM, which `differs_whole` compares.
    fn differs(&self, (cpu, bus): (&Cpu, &MemoryBus)) -> Option<String> {
        let (a, b) = (&self.cpu, cpu);
        let run = |c: &Cpu| (c.run.mode, c.run.recheck, c.run.asserted_seen, c.run.timer_due, c.run.exceptions);
        let same = a == b
            && run(a) == run(b)
            && self.bus.cycles == bus.cycles
            && self.bus.count_bias == bus.count_bias
            && *self.bus.next_event == *bus.next_event
            && self.bus.mi == bus.mi
            && self.bus.sp == bus.sp
            && self.bus.si == bus.si
            && self.bus.pi == bus.pi
            && self.bus.vi == bus.vi
            && self.bus.ai == bus.ai;
        (!same).then(|| {
            let mut parts = Vec::new();
            if a != b {
                parts.push("cpu");
            }
            if run(a) != run(b) {
                parts.push("run");
            }
            if self.bus.cycles != bus.cycles {
                parts.push("cycles");
            }
            if self.bus.count_bias != bus.count_bias {
                parts.push("count_bias");
            }
            if *self.bus.next_event != *bus.next_event {
                parts.push("next_event");
            }
            if self.bus.mi != bus.mi {
                parts.push("mi");
            }
            if self.bus.sp != bus.sp {
                parts.push("sp");
            }
            if self.bus.si != bus.si {
                parts.push("si");
            }
            if self.bus.pi != bus.pi {
                parts.push("pi");
            }
            if self.bus.vi != bus.vi {
                parts.push("vi");
            }
            if self.bus.ai != bus.ai {
                parts.push("ai");
            }
            format!(
                "diff {:?}; interpreter pc {:X} current {:X} next {:X} pending {} slot {} instructions {} cycles {} last_count {}; blocks pc {:X} current {:X} next {:X} pending {} slot {} instructions {} cycles {} last_count {}; registers {}; run {:?} vs {:?}",
                parts,
                a.pc,
                a.current_pc,
                a.next_pc,
                a.branch_pending,
                a.in_delay_slot,
                a.instructions,
                self.bus.cycles,
                a.last_count,
                b.pc,
                b.current_pc,
                b.next_pc,
                b.branch_pending,
                b.in_delay_slot,
                b.instructions,
                bus.cycles,
                b.last_count,
                (0..32).filter(|&r| a.gpr[r] != b.gpr[r]).map(|r| format!("r{r} {:X}/{:X}", a.gpr[r], b.gpr[r])).collect::<Vec<_>>().join(" "),
                run(a),
                run(b),
            )
        })
    }

    /// The whole machine, RDRAM and all.
    fn differs_whole(&self, (_, bus): (&Cpu, &MemoryBus)) -> Option<String> {
        (self.bus != *bus).then(|| "outside the processor".to_string())
    }
}
