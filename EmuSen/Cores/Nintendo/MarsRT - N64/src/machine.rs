//! The whole machine, the C# `MarsCore` without its host: its save state (Mars_Native.md §5.1), boot, the frame, and a load's derivations (§5.2).

use std::sync::Arc;

use crate::Skip;
use crate::face::{Byte, Cycle, ExecutionFace, Face};
use crate::memory::bus::{MemoryBus, RDRAM_SIZE, RDRAM_SIZE_EXPANDED};
use crate::memory::controller::ControllerPak;
use crate::cpu::cop0::{COMPARE, CONFIG, CONFIG_AT_RESET, PROCESSOR_ID, PROCESSOR_ID_REGISTER, STATUS};
use crate::cpu::Cpu;
use crate::cpu::blocks::Blocks;
use crate::cpu::hooks::stop;
use crate::memory::dp::{DpInterface, SNAPSHOT_WORDS};
use crate::memory::dp_threads::Threads;
use crate::rom::{self, Cic, RomImage};
use crate::memory::save::{SaveChip, save_type};
use crate::state::{State, StateError, StateResult, StateWriter};
use crate::vi::scan::{self as vi_scan, Presented, Scanout};

/// `StateMagic`: "MARS" little-endian.
pub const STATE_MAGIC: u32 = 0x5352_414D;
/// `StateVersion`: a state, written once the RDP's thread has drained.
pub const STATE_VERSION: i32 = 1;
/// `SnapshotVersion`: the same body, then the RDP words not yet run.
pub const SNAPSHOT_VERSION: i32 = 2;
/// `MarsCore.CycleCap`, which `_lastFrameCycles` starts at.
pub const CYCLE_CAP: i64 = 4_100_000;

/// The whole machine, as a `MarsCore` saves it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Machine {
    /// `TotalFrames`.
    pub total_frames: i64,
    /// `_lastFrameCycles`.
    pub last_frame_cycles: i64,
    pub cpu: Cpu,
    pub bus: MemoryBus,
    /// The version of the state last loaded, 1 or 2; 0 before any.
    pub loaded_version: i32,
    pub options: Skip<Options>,
    /// The recompiler, off unless set; kept across a load, since every block is compared with memory before it runs.
    pub blocks: Skip<Blocks>,
}

/// How the machine runs, none of which changes what it computes.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// C#'s `Cpu.SkipIdle`: the idle loop passed in one piece.
    pub idle_skip: bool,
    /// The idle loop runs a running signal processor to its next event at once, as C#'s `RunBlocks` does.
    pub rsp_whole: bool,
    /// `ThreadedRdp`: the display processor's list on a drain of its own, behind page marks. See Mars_Native.md §5.6.
    pub threaded_rdp: bool,
    /// `RdpWorkers`: processors sharing a threaded list, each shading the rows that are its by count.
    pub rdp_workers: usize,
    /// `DeferredPresentation`: the scan-out walked on another thread and shown one frame late.
    pub deferred: bool,
    /// `DpInterface.VerifyMarks`: every byte the drain touches checked against the marks; on in debug builds and with `EMUSEN_MARSRT_VERIFY_RDP=1`.
    pub verify_rdp: bool,
    /// `DpInterface.Scale`: the multiple the picture is drawn at beside the machine's own, the resolution times the antialiasing (Mars_Native.md §6.4).
    pub scale: i32,
    /// `DpInterface.Gpu`: the multiple shaded on a compute device when one exists; the machine's picture is never the device's.
    pub gpu: bool,
    /// Execution face controlling CPU/RSP scheduling (`Cycle` oracle or `Byte` fast face).
    pub face: ExecutionFace,
}

impl Default for Options {
    fn default() -> Self {
        let verify = cfg!(debug_assertions) || std::env::var("EMUSEN_MARSRT_VERIFY_RDP").is_ok_and(|v| v == "1");
        Options { idle_skip: true, rsp_whole: true, threaded_rdp: false, rdp_workers: 1, deferred: false, verify_rdp: verify, scale: 1, gpu: false, face: ExecutionFace::default() }
    }
}

/// RAII guard that arms `Byte` face RSP batching and flushes any open round on exit.
struct ByteModeGuard {
    bus: *mut MemoryBus,
    flush_on_drop: bool,
}

impl ByteModeGuard {
    fn enter(bus: &mut MemoryBus, resume_open: bool) -> Self {
        if !resume_open {
            if *bus.sp_byte_mode {
                bus.sp_flush_byte();
            }
            *bus.sp_byte_mode = true;
            *bus.sp_synced_cycle = bus.cycles;
            *bus.sp_deferred = !bus.sp.processor.halted;
        } else {
            *bus.sp_byte_mode = true;
        }
        ByteModeGuard { bus: bus as *mut MemoryBus, flush_on_drop: true }
    }
}

/// Flushes and disarms any open Byte-face round before entering a Cycle-face loop.
#[inline(always)]
fn disarm_byte_mode(bus: &mut MemoryBus) {
    if *bus.sp_byte_mode {
        bus.sp_flush_byte();
        *bus.sp_deferred = false;
        *bus.sp_byte_mode = false;
    }
}

impl Drop for ByteModeGuard {
    fn drop(&mut self) {
        if !self.flush_on_drop {
            return;
        }
        // SAFETY: the guard holds exclusive access to `bus` for the duration of the Byte execution scope.
        unsafe {
            let bus = &mut *self.bus;
            bus.sp_flush_byte();
            *bus.sp_deferred = false;
            *bus.sp_byte_mode = false;
        }
    }
}

/// What a state is written under: the drain waited for, or held between two words for a snapshot and resumed after (`Hold`, `Resume`).
struct Frozen<'a>(Option<&'a Threads>);

impl<'a> Frozen<'a> {
    fn new(dp: &'a DpInterface, snapshot: bool) -> Frozen<'a> {
        match dp.threads.as_deref() {
            Some(t) if snapshot => {
                t.hold();
                Frozen(Some(t))
            }
            Some(t) => {
                t.wait_all();
                Frozen(None)
            }
            None => Frozen(None),
        }
    }
}

impl Drop for Frozen<'_> {
    fn drop(&mut self) {
        if let Some(t) = self.0 {
            t.resume();
        }
    }
}

impl Machine {
    /// A machine with 4 MB or 8 MB of RDRAM; any other size is refused, as `LoadState` refuses it.
    pub fn new(rdram_bytes: usize) -> Option<Machine> {
        if rdram_bytes != RDRAM_SIZE && rdram_bytes != RDRAM_SIZE_EXPANDED {
            return None;
        }
        Some(Machine {
            total_frames: 0,
            last_frame_cycles: CYCLE_CAP,
            cpu: Cpu { soft_tlb: Skip(crate::cpu::tlb::SoftTlb::with_rdram_len(rdram_bytes as u32)), ..Cpu::default() },
            bus: MemoryBus::new(rdram_bytes),
            loaded_version: 0,
            options: Skip(Options::default()),
            blocks: Skip::default(),
        })
    }

    pub fn rdram_bytes(&self) -> usize {
        self.bus.rdram.len()
    }

    /// `MarsCore.Write`. A state cannot carry pending RDP words, since only running them would drain them.
    pub fn write_state(&self, w: &mut StateWriter, snapshot: bool) -> StateResult {
        let _frozen = Frozen::new(&self.bus.dp, snapshot);
        let pending = self.bus.dp.pending_count();
        if pending > SNAPSHOT_WORDS {
            return Err(StateError::PendingOverflow(pending as i32));
        }
        if !snapshot && pending != 0 {
            return Err(StateError::PendingInState(pending));
        }
        w.u32("Magic", STATE_MAGIC);
        w.i32("Version", if snapshot { SNAPSHOT_VERSION } else { STATE_VERSION });
        w.i32("Rdram.Length", self.bus.rdram.len() as i32);
        w.i64("TotalFrames", self.total_frames);
        w.i64("_lastFrameCycles", self.last_frame_cycles);
        w.group("Cpu", |w| self.cpu.write_state(w));
        self.bus.write_state_all(w, snapshot);
        Ok(())
    }

    pub fn state_size(&self, snapshot: bool) -> StateResult<usize> {
        let mut w = StateWriter::counter();
        self.write_state(&mut w, snapshot)?;
        Ok(w.len())
    }

    /// Writes into `out`, which must hold `state_size` bytes; returns the bytes written.
    pub fn save_state(&self, out: &mut [u8], snapshot: bool) -> StateResult<usize> {
        let mut w = StateWriter::new(out);
        self.write_state(&mut w, snapshot)?;
        if w.overflowed() {
            return Err(StateError::BufferTooSmall { needed: w.len() });
        }
        Ok(w.len())
    }

    pub fn save_state_vec(&self, snapshot: bool) -> StateResult<Vec<u8>> {
        let mut out = vec![0; self.state_size(snapshot)?];
        self.save_state(&mut out, snapshot)?;
        Ok(out)
    }

    /// One line per field, `offset length type path`, in the order written; the C# side walks its own to compare.
    pub fn layout(&self, snapshot: bool) -> StateResult<String> {
        let mut w = StateWriter::layout();
        self.write_state(&mut w, snapshot)?;
        Ok(w.into_layout())
    }

    /// `MarsCore.LoadState`: a state of the other known RDRAM size rebuilds the machine to it. A failed load changes nothing.
    pub fn load_state(&mut self, data: &[u8]) -> StateResult {
        let (mut r, version) = emusen_native::shell::open_state(data, STATE_MAGIC, |v| v == STATE_VERSION || v == SNAPSHOT_VERSION)?;
        let rdram = r.i32()?;
        let mut machine = usize::try_from(rdram).ok().and_then(Machine::new).ok_or(StateError::RdramSize(rdram))?;

        machine.total_frames = r.i64()?; // TotalFrames
        machine.last_frame_cycles = r.i64()?; // _lastFrameCycles
        machine.cpu.read_state(&mut r)?; // Cpu
        machine.bus.read_state_all(&mut r, version == SNAPSHOT_VERSION)?; // Bus
        machine.loaded_version = version;
        self.carry_host_state_into(&mut machine);
        machine.bus.vi_rebase();
        machine.bus.ai_rebase();
        *self = machine;
        Ok(())
    }

    /// Moves host-owned state (options, JIT blocks, hooks, RSP caches, AI limit, and lent GPU device) into a rebuilt machine.
    fn carry_host_state_into(&mut self, machine: &mut Machine) {
        machine.options = self.options;
        machine.blocks = std::mem::take(&mut self.blocks);
        machine.blocks.invalidate_fetch();
        std::mem::swap(&mut machine.bus.page_gen, &mut self.bus.page_gen);
        std::mem::swap(&mut machine.bus.rdp_page_gen, &mut self.bus.rdp_page_gen);
        machine.bus.bump_all_page_gens();
        machine.cpu.run.tlb_generation = self.cpu.run.tlb_generation.wrapping_add(1);
        machine.cpu.hooks = std::mem::take(&mut self.cpu.hooks);
        machine.cpu.hooks.last_raster_hit = None;
        let new_rdram = machine.rdram_bytes();
        if new_rdram != self.rdram_bytes() {
            if !machine.cpu.hooks.cdl_maps[0].is_empty() {
                machine.cpu.hooks.cdl_maps[0].resize(new_rdram, 0);
            }
            machine.blocks.clear();
        }
        machine.bus.sp.trace = std::mem::take(&mut self.bus.sp.trace);
        machine.bus.sp.decoded = std::mem::take(&mut self.bus.sp.decoded);
        machine.bus.sp.decoded.invalidate_horizon();
        machine.bus.sp.processor.simd = self.bus.sp.processor.simd;
        machine.bus.ai.limit = self.bus.ai.limit;
        // The device outlives a state read or reset, emptied as the shadow is (`ResetScaled`), rather than being opened again.
        self.bus.dp.join();
        machine.bus.dp.multiple.0.take_device_from(&mut self.bus.dp.multiple.0);
    }
}

/// `Boot`: what the PIF would have done. See Mars_Boot.md §1.
pub mod boot {
    pub const BOOT_CODE_LENGTH: usize = 0x1000;
    pub const MEMORY_SIZE_AT: u32 = 0x318;
    pub const MEMORY_SIZE_AT_6105: u32 = 0x3F0;
    pub const ENTRY_POINT: u64 = 0xFFFF_FFFF_A400_0040;
    pub const STACK_POINTER: u64 = 0xFFFF_FFFF_A400_1FF0;
    pub const IPL2_RETURN_ADDRESS: u64 = 0xFFFF_FFFF_A400_1550;
    pub const IPL2_HEAD: [u32; 8] = [0x3C0DBFC0, 0x8DA807FC, 0x25AD07C0, 0x31080080, 0x5500FFFC, 0x3C0DBFC0, 0x8DA80024, 0x3C0BB000];
}

/// `Boot.HandOff`: the cartridge's boot code in DMEM, IPL2's head in IMEM, and the registers the boot code is entitled to.
pub fn hand_off(bus: &mut MemoryBus, cpu: &mut Cpu, rom: Arc<RomImage>) {
    let n = boot::BOOT_CODE_LENGTH.min(rom.rom.len());
    bus.sp_dmem[..n].copy_from_slice(&rom.rom[..n]);
    for (i, word) in boot::IPL2_HEAD.iter().enumerate() {
        bus.sp_imem[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    bus.sp.decoded.invalidate_horizon();
    bus.sp_clear_poll();
    let size_at = if rom.cic == Cic::Nus6105 { boot::MEMORY_SIZE_AT_6105 } else { boot::MEMORY_SIZE_AT } as usize;
    let size = bus.rdram.len() as u32;
    bus.rdram[size_at..size_at + 4].copy_from_slice(&size.to_be_bytes());
    bus.bump_page_gen(size_at as u32);

    cpu.pc = boot::ENTRY_POINT;
    cpu.next_pc = boot::ENTRY_POINT + 4;
    cpu.gpr[11] = boot::ENTRY_POINT;
    cpu.gpr[29] = boot::STACK_POINTER;
    cpu.gpr[31] = boot::IPL2_RETURN_ADDRESS;
    cpu.gpr[20] = if rom.is_pal { 0 } else { 1 };
    cpu.gpr[22] = rom::seed(rom.cic) as u64;
    cpu.cop0[STATUS] = 0x3400_0000;
    cpu.cop0[COMPARE] = 0xFFFF_FFFF;
    cpu.cop0[PROCESSOR_ID_REGISTER] = PROCESSOR_ID;
    cpu.cop0[CONFIG] = CONFIG_AT_RESET;
    *bus.cart = Some(rom);
    cpu.cop0_written(bus);
}

impl Machine {
    /// The bus and processor as built, then `Boot.HandOff`; what the corpus runs, and what `load_rom` starts from.
    pub fn boot(rom: Arc<RomImage>, expansion_pak: bool) -> Machine {
        let mut bus = MemoryBus::new(if expansion_pak { RDRAM_SIZE_EXPANDED } else { RDRAM_SIZE });
        let mut cpu = Cpu::power_on(&bus);
        hand_off(&mut bus, &mut cpu, rom);
        Machine { total_frames: 0, last_frame_cycles: CYCLE_CAP, cpu, bus, loaded_version: 0, options: Skip(Options::default()), blocks: Skip::default() }
    }

    /// `MarsCore.LoadRom` less the host: boot, then `LoadSaves` from the files the host read, or none.
    pub fn load_rom(rom: Arc<RomImage>, expansion_pak: bool, saved: Option<Vec<u8>>, pak: Option<Vec<u8>>) -> Machine {
        let mut machine = Machine::boot(rom.clone(), expansion_pak);
        let mut kind = rom.declared_save_type();
        if kind == save_type::UNKNOWN
            && let Some(saved) = &saved
        {
            kind = SaveChip::from_save_length(saved.len());
        }
        machine.bus.save = SaveChip::with_saved(kind, saved.map(Arc::new));
        machine.bus.si.controllers[0].pak = Some(ControllerPak::new(pak.as_deref()));
        machine
    }

    /// The Controller Paks of ports 2 to 4, each from its file, or a formatted one where `every_port` asks for one with no file;
    /// a port neither names is left empty, as C# Mars leaves it (Mars_Native.md §7.7).
    pub fn insert_paks(&mut self, files: [Option<&[u8]>; 3], every_port: bool) {
        for (port, file) in self.bus.si.controllers[1..].iter_mut().zip(files) {
            if file.is_some() || every_port {
                port.pak = Some(ControllerPak::new(file));
            }
        }
    }

    /// `Settle`, which a C# save runs before it writes.
    pub fn settle(&mut self) {
        if self.options.face == ExecutionFace::Byte || *self.bus.sp_byte_mode {
            self.bus.sp_flush_byte();
            *self.bus.sp_deferred = false;
            *self.bus.sp_byte_mode = false;
        }
        self.bus.settle();
    }

    /// Switches execution face at a quiet boundary, settling any open round first.
    pub fn set_face(&mut self, face: ExecutionFace) {
        if self.options.face != face {
            self.settle();
            self.options.face = face;
        }
    }

    /// Cold-resets CPU and RCP state while preserving cartridge, saves, paks, options, hooks, and lent GPU device.
    pub fn reset(&mut self) {
        let mut machine = match self.bus.cart.as_ref().cloned() {
            Some(rom) => Machine::boot(rom, self.rdram_bytes() == RDRAM_SIZE_EXPANDED),
            None => Machine::new(self.rdram_bytes()).expect("valid RDRAM size"),
        };
        let rdram_bytes = machine.rdram_bytes();
        self.carry_host_state_into(&mut machine);
        machine.cpu.hooks.clear_transient_on_load(rdram_bytes);
        machine.bus.rom_patches = std::mem::take(&mut self.bus.rom_patches);
        machine.bus.save = std::mem::take(&mut self.bus.save);
        machine.bus.save.reset();
        for (dst, src) in machine.bus.si.controllers.iter_mut().zip(self.bus.si.controllers.iter_mut()) {
            dst.present = src.present;
            dst.buttons = src.buttons;
            dst.stick_x = src.stick_x;
            dst.stick_y = src.stick_y;
            dst.pak = src.pak.take();
        }
        *machine.bus.sp_byte_mode = false;
        *machine.bus.sp_deferred = false;
        *machine.bus.sp_synced_cycle = 0;
        *machine.bus.sp.poll_latched = false;
        *machine.bus.sp.poll_skip_pc = None;
        *self = machine;
        self.apply_threads();
    }

    /// `RunFrame` without rendering or the debugger: to the VI's next field, or the cap; `RunQuietly` with the idle loop.
    pub fn run_frame(&mut self) {
        match self.options.face {
            ExecutionFace::Cycle => self.run_frame_in::<Cycle>(),
            ExecutionFace::Byte => self.run_frame_in::<Byte>(),
        }
    }

    /// Monomorphized frame loop for execution face `F`.
    pub fn run_frame_in<F: Face>(&mut self) {
        self.apply_threads();
        let start = self.bus.cycles;
        let fields = self.bus.vi.fields;
        let cap_at = start + CYCLE_CAP;
        let Options { idle_skip, rsp_whole, .. } = *self.options;
        let (cpu, bus) = (&mut self.cpu, &mut self.bus);
        if !F::BYTE {
            disarm_byte_mode(bus);
        }
        let _byte_guard = F::BYTE.then(|| ByteModeGuard::enter(bus, false));
        if self.blocks.on {
            self.blocks.run_frame_in::<F>(cpu, bus, cap_at, idle_skip, rsp_whole);
        } else {
            while bus.vi.fields == fields && bus.cycles < cap_at {
                if idle_skip && cpu.pc == cpu.run.idle_at && cpu.try_idle_in::<F>(bus, cap_at, rsp_whole) {
                    continue;
                }
                cpu.step_in::<F, false>(bus);
            }
        }
        drop(_byte_guard);
        self.last_frame_cycles = self.bus.cycles - start;
        self.total_frames += 1;
    }

    /// `RunFrame`'s observed loop: the interpreter alone, the tables consulted before every instruction, and a return with the
    /// reasons (`hooks::stop`) as soon as one holds, `FRAME` at the field's end. With `unchecked` the first instruction runs without
    /// the tables, as the instruction a halt stopped in front of does; with `continuing` the frame the last call stopped inside goes
    /// on, its start and its cap kept, as C#'s loop keeps them across a check that said no, where a halt the host returned from
    /// begins the frame's clock again at the next call, as C#'s `RunFrame` does. Exact: it computes what `run_frame` computes
    /// (Mars_Native.md §6.5).
    pub fn run_frame_debug(&mut self, unchecked: bool, continuing: bool) -> u32 {
        match self.options.face {
            ExecutionFace::Cycle => self.run_frame_debug_in::<Cycle>(unchecked, continuing),
            ExecutionFace::Byte => self.run_frame_debug_in::<Byte>(unchecked, continuing),
        }
    }

    /// Monomorphized observed debugger frame loop for execution face `F`.
    pub fn run_frame_debug_in<F: Face>(&mut self, unchecked: bool, continuing: bool) -> u32 {
        self.apply_threads();
        let (cpu, bus) = (&mut self.cpu, &mut self.bus);
        cpu.hooks.stop_detail = 0;
        let frame_continuing = continuing && cpu.hooks.frame_open;
        if !frame_continuing {
            cpu.hooks.frame_open = true;
            cpu.hooks.frame_start = bus.cycles;
            cpu.hooks.frame_fields = bus.vi.fields;
        }
        let resume_open = frame_continuing && *bus.sp_byte_mode;
        if !F::BYTE {
            disarm_byte_mode(bus);
        }
        let mut byte_guard = F::BYTE.then(|| ByteModeGuard::enter(bus, resume_open));
        let (start, fields) = (cpu.hooks.frame_start, cpu.hooks.frame_fields);
        let cap_at = start + CYCLE_CAP;
        let mut unchecked = unchecked;
        let cart_pal = bus.cart.as_ref().is_some_and(|c| c.is_pal);
        while bus.vi.fields == fields && bus.cycles < cap_at {
            let pc = cpu.pc;
            if !unchecked {
                let mut why = cpu.hooks.stop_before(pc);
                if cpu.peek_read_ahead(bus) {
                    why |= stop::READ;
                }
                if why != stop::FRAME {
                    if why == stop::RING
                        && let Some(guard) = byte_guard.as_mut()
                    {
                        guard.flush_on_drop = false;
                    }
                    cpu.hooks.flush();
                    return why;
                }
            }
            unchecked = false;
            let raster_armed = cpu.hooks.stop_scanline != crate::cpu::hooks::raster::NONE;
            let prev_raster = if raster_armed {
                Some(bus.vi.raster_pos(bus.cycles, self.total_frames as u64, cart_pal))
            } else {
                None
            };
            cpu.hooks.record(pc);
            cpu.step_in::<F, true>(bus);
            if let Some(prev) = prev_raster {
                let cur_frame = self.total_frames as u64 + u64::from(bus.vi.fields != fields);
                let cur = bus.vi.raster_pos(bus.cycles, cur_frame, cart_pal);
                let rwhy = cpu.hooks.check_raster_stop(&prev, &cur);
                if rwhy != stop::FRAME {
                    let mut why = rwhy;
                    if cpu.hooks.data_pending {
                        cpu.hooks.data_pending = false;
                        why |= stop::DATA;
                    }
                    if cpu.hooks.interrupt_taken {
                        cpu.hooks.interrupt_taken = false;
                        why |= stop::INTERRUPT;
                    }
                    if why & (stop::DATA | stop::INTERRUPT | stop::READ) == 0 {
                        cpu.hooks.stop_detail = ((cur.scanline as u32 as u64) << 32) | (cur.dot as u32 as u64);
                    }
                    cpu.hooks.flush();
                    return why;
                }
            }
        }
        drop(byte_guard);
        if cpu.hooks.cdl_armed[crate::ffi::space::RDRAM as usize] && (self.bus.vi.registers[0] & 3) >= 2 {
            let bpp = if (self.bus.vi.registers[0] & 3) == 3 { 4usize } else { 2usize };
            let origin = (self.bus.vi.registers[1] & 0x00FF_FFFF) as usize;
            let width = (self.bus.vi.registers[2] & 0x0FFF) as usize;
            let v_start = (self.bus.vi.registers[10] >> 16) & 0x3FF;
            let v_end = self.bus.vi.registers[10] & 0x3FF;
            let v_scale = self.bus.vi.registers[13] & 0xFFF;
            let lines = if v_end > v_start { (((v_end - v_start) as usize * v_scale.max(0x400) as usize) >> 11).clamp(1, 576) } else { 240 };
            let bytes = width.saturating_mul(lines).saturating_mul(bpp);
            if bytes > 0 {
                cpu.hooks.mark_cdl(crate::ffi::space::RDRAM as usize, origin, bytes, crate::cpu::hooks::cdl::DRAWN_PPU as u8);
            }
        }
        cpu.hooks.flush();
        cpu.hooks.swap_events_frame();
        cpu.hooks.frame_open = false;
        self.last_frame_cycles = self.bus.cycles - start;
        self.total_frames += 1;
        stop::FRAME
    }

    /// The recompiler on or off; exact either way, and off by default. See Mars_Native.md §5.8.
    pub fn set_recompiler(&mut self, on: bool) {
        self.blocks.on = on;
    }

    /// The signal processor's vector unit in host vectors or element by element; on only where the host has it (Mars_Native.md §6.10).
    pub fn set_rsp_simd(&mut self, on: bool) {
        *self.bus.sp.processor.simd = on && crate::rsp::simd_supported();
    }

    /// The signal processor through its decoded table or the interpreter; exact either way, and it survives a state load (Mars_Native.md §6.12).
    pub fn set_rsp_blocks(&mut self, on: bool) {
        self.bus.sp.decoded.on = on;
        self.bus.sp_clear_poll();
    }

    /// The interpreter alone, as the corpus runs it: `Cpu.Step`, the given number of times; through the blocks when they are on.
    pub fn run_steps(&mut self, steps: u64) {
        match self.options.face {
            ExecutionFace::Cycle => self.run_steps_in::<Cycle>(steps),
            ExecutionFace::Byte => self.run_steps_in::<Byte>(steps),
        }
    }

    /// Monomorphized exact-step loop for execution face `F`.
    pub fn run_steps_in<F: Face>(&mut self, steps: u64) {
        self.apply_threads();
        let (cpu, bus) = (&mut self.cpu, &mut self.bus);
        if !F::BYTE {
            disarm_byte_mode(bus);
        }
        let _byte_guard = F::BYTE.then(|| ByteModeGuard::enter(bus, false));
        if self.blocks.on {
            return self.blocks.run_steps_in::<F>(cpu, bus, steps);
        }
        for _ in 0..steps {
            cpu.step_in::<F, false>(bus);
        }
    }

    /// `MarsCore.LoadState`: the state read, then everything C# derives after reading it. See Mars_Native.md §5.2.
    pub fn restore_state(&mut self, data: &[u8]) -> StateResult {
        let cart = self.bus.cart.clone();
        let patches = self.bus.rom_patches.clone();
        let saved = self.bus.save.saved.clone();
        self.load_state(data)?;
        self.bus.cart = cart;
        self.bus.rom_patches = patches;
        self.bus.save.saved = saved;
        self.derive_after_load();
        self.apply_threads();
        Ok(())
    }

    /// `ThreadedRdp`'s setter: the drain started with the shadow taken from the processor, or joined and ended.
    pub fn set_threaded_rdp(&mut self, on: bool) {
        self.options.threaded_rdp = on;
        self.apply_threads();
    }

    /// `RdpWorkers`' setter, clamped as C# clamps it to one to eight; a running drain restarts with the count.
    pub fn set_rdp_workers(&mut self, workers: usize) {
        self.options.rdp_workers = workers.clamp(1, 8);
        self.apply_threads();
    }

    /// `DeferredPresentation`'s setter; a walk still out is joined at the next `present` or `join_presentation`.
    pub fn set_deferred(&mut self, on: bool) {
        self.options.deferred = on;
    }

    pub fn set_verify_rdp(&mut self, on: bool) {
        self.options.verify_rdp = on;
        self.apply_threads();
    }

    /// `Scale`'s setter: the multiple the picture is drawn at, one to eight as C# clamps it; a change takes effect at the next frame.
    pub fn set_scale(&mut self, scale: i32) {
        self.options.scale = scale.clamp(1, 8);
        self.apply_threads();
    }

    /// Stores the host-lent Vulkan device and `done` timeline semaphore for zero-copy `DEVICE_PICTURE` output.
    pub fn set_gpu_lend(&mut self, lend: Option<(crate::rdp::gpu::Lent, u64)>) {
        self.bus.dp.multiple.0.lend = lend;
    }

    /// `Gpu`'s setter: the device asked for; what it got is `bus.dp.gpu_report()`.
    pub fn set_gpu(&mut self, on: bool) {
        self.options.gpu = on;
        self.apply_threads();
    }

    /// The drain and the multiple made to match the options; a load's words are replayed first, so none is left for the drain.
    fn apply_threads(&mut self) {
        self.bus.dp_set_scale(self.options.scale);
        self.bus.dp_set_gpu(self.options.gpu);
        let want = self.options.threaded_rdp && self.bus.dp.pending.is_empty();
        self.bus.dp_set_threaded(want, self.options.verify_rdp, self.options.rdp_workers);
    }

    /// `Join`: everything handed over has run and the marks are clear.
    pub fn join_rdp(&mut self) {
        self.bus.dp.join();
    }

    /// `RunFrame`'s presentation: deferred on host pictures, or direct without a frame of CPU deferral on a lent device.
    pub fn present(&mut self, out: &mut Scanout) -> Presented {
        if self.options.deferred && !self.bus.dp.multiple.on_device() {
            vi_scan::present_deferred(&mut self.bus, out)
        } else {
            vi_scan::present_now(&mut self.bus, out)
        }
    }

    /// `Present`: at once whatever the mode, as a load presents; a walk still out is joined first.
    pub fn present_now(&mut self, out: &mut Scanout) -> Presented {
        vi_scan::present_now(&mut self.bus, out)
    }

    /// `JoinPresentation`: the walk still out, if one is, finished and made the shown picture; true when it was.
    pub fn join_presentation(&mut self, out: &mut Scanout) -> bool {
        out.join()
    }

    /// What `MemoryBus.ReadState` and `LoadState` run after the fields: drops, rebases, replays, `Cop0Written`. The battery files'
    /// `Dirty` stay as the state says; that the files need writing after a load is the host's to know, kept outside the state
    /// (Mars_Native.md §7.4).
    fn derive_after_load(&mut self) {
        let bus = &mut self.bus;
        *bus.written += 1;
        bus.ai.drop_undrained();
        bus.vi_rebase();
        bus.ai_rebase();
        bus.reschedule();
        // C#'s Rdp.Refresh ran in the RDP's own read_state.
        bus.dp_replay_pending();
        self.cpu.run.idle_at = u64::MAX;
        self.cpu.cop0_written(&self.bus);
        let rdram = self.rdram_bytes();
        self.cpu.hooks.clear_transient_on_load(rdram);
    }

    /// `SetButton`'s `Press`: one mask of the joybus's sixteen button bits.
    pub fn press(&mut self, port: usize, mask: u16, pressed: bool) {
        if let Some(c) = self.bus.si.controllers.get_mut(port) {
            c.buttons = if pressed { c.buttons | mask } else { c.buttons & !mask };
        }
    }

    /// `SetControllerConnected`: a port with a controller answers the joybus, one without does not.
    pub fn set_present(&mut self, port: usize, present: bool) {
        if let Some(c) = self.bus.si.controllers.get_mut(port) {
            c.present = present;
        }
    }

    /// `SetAxis`'s stick: 0 is X and 1 is Y, already scaled and turned as C# turns them.
    pub fn set_stick(&mut self, port: usize, axis: u32, value: i8) {
        if let Some(c) = self.bus.si.controllers.get_mut(port) {
            if axis == 0 {
                c.stick_x = value;
            } else {
                c.stick_y = value;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::controller::ControllerPak;
    use crate::memory::save::SaveChip;

    fn busy() -> Machine {
        let mut m = Machine::new(RDRAM_SIZE_EXPANDED).unwrap();
        m.total_frames = 1234;
        m.cpu.gpr[5] = 0xDEAD_BEEF;
        m.cpu.tlb.entries[31].page_mask = 0x1FFE000;
        m.bus.rdram[0x7F_FFFF] = 0x5A;
        m.bus.dp.processor.tiles[7].th = -9;
        m.bus.si.due = 0x1_2345_6789;
        m.bus.si.pending_read = 0x1000;
        m.bus.registers.insert(0x0450_0010, 7);
        m.bus.save = SaveChip::new(crate::memory::save::save_type::FLASH_RAM);
        m.bus.si.controllers[2].pak = Some(ControllerPak::default());
        m
    }

    #[test]
    fn a_state_reads_back_into_the_machine_that_wrote_it() {
        for snapshot in [false, true] {
            let mut m = busy();
            if snapshot {
                m.bus.dp.pending = vec![1, 2, 3];
            }
            let bytes = m.save_state_vec(snapshot).unwrap();
            assert_eq!(bytes.len(), m.state_size(snapshot).unwrap());

            let mut loaded = Machine::new(RDRAM_SIZE).unwrap();
            loaded.load_state(&bytes).unwrap();
            m.loaded_version = if snapshot { SNAPSHOT_VERSION } else { STATE_VERSION };
            assert_eq!(loaded, m);
            assert_eq!(loaded.save_state_vec(snapshot).unwrap(), bytes);
        }
    }

    #[test]
    fn the_layout_covers_every_byte_once_in_order() {
        let m = busy();
        let layout = m.layout(true).unwrap();
        let mut next = 0usize;
        for line in layout.lines() {
            let mut parts = line.split(' ');
            let offset: usize = parts.next().unwrap().parse().unwrap();
            let length: usize = parts.next().unwrap().parse().unwrap();
            assert_eq!(offset, next, "{line}");
            next += length;
        }
        assert_eq!(next, m.state_size(true).unwrap());
    }

    /// No Mars state has one, since every class field is built with its owner; C# then reads none of its fields.
    #[test]
    fn a_class_whose_flag_is_clear_has_no_fields_in_the_stream() {
        let mut m = busy();
        m.bus.is_viewer.memory[9] = 0x77;
        let bytes = m.save_state_vec(false).unwrap();
        let layout = m.layout(false).unwrap();
        let find = |path: &str| -> (usize, usize) {
            let line = layout.lines().find(|l| l.ends_with(&format!(" {path}"))).unwrap();
            let mut parts = line.split(' ');
            (parts.next().unwrap().parse().unwrap(), parts.next().unwrap().parse().unwrap())
        };
        let (flag, _) = find("Bus.IsViewer");
        let (memory, length) = find("Bus.IsViewer._memory");
        let mut cut = bytes[..memory].to_vec();
        cut[flag] = 0;
        cut.extend_from_slice(&bytes[memory + length..]);

        let mut loaded = Machine::new(RDRAM_SIZE).unwrap();
        loaded.load_state(&cut).unwrap();
        m.bus.is_viewer = Default::default();
        m.loaded_version = STATE_VERSION;
        assert_eq!(loaded, m);
    }

    #[test]
    fn a_failed_load_leaves_the_machine_as_it_was() {
        let mut m = busy();
        let bytes = m.save_state_vec(false).unwrap();
        let before = m.clone();
        assert!(matches!(m.load_state(&bytes[..bytes.len() - 1]), Err(StateError::Truncated { .. })));
        assert_eq!(m, before);
        let mut wrong = bytes.clone();
        wrong[8] = 3;
        assert_eq!(m.load_state(&wrong), Err(StateError::RdramSize(i32::from_le_bytes([3, 0, 0x80, 0]))));
    }

    #[test]
    fn a_state_refuses_pending_words_and_a_snapshot_carries_them() {
        let mut m = busy();
        m.bus.dp.pending = vec![9];
        assert_eq!(m.state_size(false), Err(StateError::PendingInState(1)));
        assert_eq!(m.state_size(true).unwrap(), {
            m.bus.dp.pending.clear();
            m.state_size(false).unwrap() + 4 + 8 * SNAPSHOT_WORDS
        });
    }

    #[test]
    fn corrupt_rdp_vi_or_ai_state_fields_are_rejected_without_mutating_machine() {
        let m = busy();
        let bytes = m.save_state_vec(false).unwrap();
        let layout = m.layout(false).unwrap();
        let offset_of = |suffix: &str| -> usize {
            let line = layout.lines().find(|l| l.ends_with(suffix)).unwrap_or_else(|| panic!("missing layout {suffix}"));
            line.split(' ').next().unwrap().parse().unwrap()
        };
        let mut target = Machine::new(RDRAM_SIZE).unwrap();
        let before = target.clone();
        for (suffix, corrupt) in [
            ("._taken", 22i32.to_le_bytes().to_vec()),
            ("Vi._debt", (-1i64).to_le_bytes().to_vec()),
            ("Ai._queued", 3i32.to_le_bytes().to_vec()),
        ] {
            let off = offset_of(suffix);
            let mut bad = bytes.clone();
            bad[off..off + corrupt.len()].copy_from_slice(&corrupt);
            assert_eq!(target.load_state(&bad), Err(StateError::Corrupt), "{suffix}");
            assert_eq!(target, before, "{suffix}");
        }
    }
}
