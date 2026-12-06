//! Execution faces for MarsRT: `Cycle` (1-cycle oracle) and `Byte` (round-batched fast face).

/// Selects how MarsRT schedules the VR4300 and RSP.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExecutionFace {
    /// 1-cycle CPU/RSP lockstep oracle.
    #[default]
    Cycle,
    /// 64-cycle CPU/RSP round scheduler, 2:3 RCP clock, and idempotent RSP poll skip.
    Byte,
}

impl ExecutionFace {
    pub fn as_str(self) -> &'static str {
        match self {
            ExecutionFace::Cycle => "cycle",
            ExecutionFace::Byte => "byte",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "cycle" => Some(ExecutionFace::Cycle),
            "byte" => Some(ExecutionFace::Byte),
            _ => None,
        }
    }
}

/// Compile-time execution face marker monomorphized through the hot CPU/bus loops.
pub trait Face: Copy + Send + Sync + 'static {
    const KIND: ExecutionFace;
    const BYTE: bool;
    /// Fixed CPU cycle quantum between mandatory RSP syncs (0 = every instruction).
    const ROUND: i64;
    /// True when RSP steps at the hardware 2:3 RCP-to-VR4300 clock ratio.
    const RSP_2_3_CLOCK: bool;
    /// True when proven idempotent tight RSP spin-poll loops fast-forward within a batch.
    const RSP_POLL_SKIP: bool;
}

/// Cycle-accurate 1:1 CPU/RSP lockstep oracle.
#[derive(Clone, Copy, Debug)]
pub struct Cycle;

impl Face for Cycle {
    const KIND: ExecutionFace = ExecutionFace::Cycle;
    const BYTE: bool = false;
    const ROUND: i64 = 0;
    const RSP_2_3_CLOCK: bool = false;
    const RSP_POLL_SKIP: bool = false;
}

/// Byte-accurate fast face with deterministic 64-cycle rounds and 2:3 RCP clock.
#[derive(Clone, Copy, Debug)]
pub struct Byte;

impl Face for Byte {
    const KIND: ExecutionFace = ExecutionFace::Byte;
    const BYTE: bool = true;
    const ROUND: i64 = 64;
    const RSP_2_3_CLOCK: bool = true;
    const RSP_POLL_SKIP: bool = true;
}

/// End cycle of the deterministic 64-cycle round containing `cycles`.
#[inline(always)]
pub const fn round_end(cycles: i64) -> i64 {
    ((cycles >> 6) + 1) << 6
}

/// Stateless telescoping 2:3 RSP step count across `[from, to)`.
#[inline(always)]
pub const fn rsp_ticks_2_3(from: i64, to: i64) -> i64 {
    (to * 2).div_euclid(3) - (from * 2).div_euclid(3)
}
