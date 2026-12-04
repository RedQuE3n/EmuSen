//! The session, run control, memory, processors and disassembly groups, and the states, logs, events and games the
//! table also answers: the C# `SessionService.Machine` and its neighbours (EmuSen_DianaSh.md §9.2, §13.15).

use emusen_core_host::Machine;
use emusen_crystal_debug::breakpoints::{BreakpointRegistry, CallKind};
use emusen_crystal_debug::context::Set;
use emusen_crystal_debug::Debugger;
use emusen_native::core::sys::{caps, status as core_status};
use emusen_native::debug::{disasm as disasm_flag, raster};
use serde_json::Value;
use emusen_session_service::abi::{PROCESSOR_SESSION, run, status};

use super::args::{self, Raw};
use super::{Answer, Call, int32, not_supported, processor_of, refused, registers_json, space};
use crate::engine::Engine;
use crate::json::Json;

/// The engine's debugger and its machine.
pub(crate) fn dm(e: &mut Engine) -> (&mut Debugger, Option<&mut Machine>) {
    (&mut e.debug.d, e.machine.as_mut())
}

/// The sessions this provider serves: itself, the current one, `Sessions`.
pub fn sessions(c: &Call) -> Answer<Vec<u8>> {
    let name = c.s.engine.lock().unwrap_or_else(|p| p.into_inner()).name.clone();
    let mut j = Json::new();
    j.begin_array().begin_object().int("id", c.s.id as i64).str("engine", &name).bool("current", true).end_object().end_array();
    Ok(j.finish().into_bytes())
}

/// A session's capabilities, named for the groups that answer NOT_SUPPORTED without them, `Capabilities`.
fn capabilities(e: &mut Engine) -> Vec<&'static str> {
    let has_audio_peek = e.claims(caps::AUDIO_PEEK);
    let has_phases = e.claims(caps::PHASES);
    let has_telemetry = e.claims(caps::TELEMETRY);
    let has_trace = e.claims(caps::DEBUG_TRACE);
    let has_hw_events = e.claims(caps::DEBUG_EVENTS);
    let has_cdl = e.claims(caps::DEBUG_CDL);
    let has_mmio = emusen_systems::mmio::has_schema(&e.debug.d.info().system);
    let (d, m) = dm(e);
    let mut caps = vec!["breakpoints", "watches", "frame_logs", "cheats"];
    let halts = d.halts();
    let coprocessor = d.coprocessor().is_some();
    if coprocessor {
        caps.push("coprocessor_breakpoints");
    }
    if halts {
        caps.push("coverage");
        caps.push("counters");
    }
    if halts && coprocessor {
        caps.push("coprocessor_coverage");
    }
    if halts {
        caps.push("call_stack");
        caps.push("profile");
    }
    if has_trace {
        caps.push("trace");
    }
    if has_hw_events {
        caps.push("hw_events");
    }
    if has_cdl {
        caps.push("cdl");
    }
    if has_mmio {
        caps.push("mmio");
    }
    caps.push("labels");
    caps.push("freezes");
    if !d.processors().is_empty() {
        caps.push("expressions");
    }
    if !d.info().units.is_empty() {
        caps.push("units");
    }
    if has_audio_peek {
        caps.push("audio_peek");
    }
    if has_phases {
        caps.push("phases");
    }
    if has_telemetry {
        caps.push("telemetry");
    }
    if m.is_some_and(|m| !d.dma_channels(m).is_empty()) {
        caps.push("dma_channels");
    }
    if !d.interrupt_vectors().is_empty() {
        caps.push("vectors");
    }
    caps.push("states");
    caps
}

/// Session summary JSON including run halt/pause flags and supported capability names.
pub fn info(c: &Call) -> Answer<Vec<u8>> {
    c.target()?;
    c.read(|e, run| {
        let caps = capabilities(e);
        let mut j = Json::new();
        j.begin_object()
            .int("id", c.s.id as i64)
            .str("engine", &e.name)
            .str("system", &e.debug.d.info().system)
            .str("byte_order", if e.debug.d.big_endian() { "big" } else { "little" })
            .int("frame", e.total_frames())
            .int("max_sprites", e.debug.d.max_sprites() as i64)
            .int("tilemap_entry_stride", e.debug.d.tilemap_entry_stride() as i64)
            .bool("halted", run.halted)
            .bool("paused", run.paused)
            .strs("capabilities", caps)
            .end_object();
        Ok(j.finish().into_bytes())
    })
}

/// The core's own words for its state, `GetSummaryText`.
pub fn summary(c: &Call) -> Answer<Vec<u8>> {
    c.target()?;
    c.read(|e, _| {
        let version = e.info.get("version").and_then(serde_json::Value::as_str).unwrap_or("").to_string();
        let display = e.display_name.clone();
        let (d, m) = dm(e);
        Ok(match m {
            Some(m) => d.summary(m, &display, &version),
            None => format!("{display} {version}, no game"),
        }
        .into_bytes())
    })
}

/// `Halting`: the registry of a processor that can halt.
fn halting<'d>(d: &'d mut Debugger, core: &str, processor: u32) -> Answer<&'d mut BreakpointRegistry> {
    let p = processor_of(d, core, processor)?;
    if let Some(i) = p {
        let cpus = d.processors();
        if !cpus[i].can_halt {
            return Err(not_supported(format!("{} cannot be halted by this core, so it cannot be stepped.", cpus[i].name)));
        }
    }
    d.registry_of(p).ok_or_else(|| not_supported("This cartridge has no coprocessor to step."))
}

/// Maps a core ABI negative status code to a session service status code.
pub(crate) fn map_core_status(code: i32, words: String) -> (i32, String) {
    let svc = match code {
        c if c == core_status::READ_ONLY => status::READ_ONLY,
        c if c == core_status::NOT_SUPPORTED => status::NOT_SUPPORTED,
        c if c == core_status::NO_SUCH_SPACE => status::NO_SUCH_SPACE,
        c if c <= status::NO_SESSION && c >= status::FAULT => c,
        _ => status::FAULT,
    };
    refused(svc, words)
}

/// What run control arms of the debugger, `OwnRunControl`, the request kept for `events_drain`.
fn own_run_control(c: &Call, e: &mut Engine, op: u32, processor: u32, argument: i64) -> Answer<i64> {
    c.target()?;
    let core = e.name.clone();
    let (d, m) = dm(e);
    let mut request = "step";
    let mut result = 0;
    match op {
        run::PAUSE => return Err(not_supported("This provider has no frame loop to pause; pausing is the frontend's (emusen.frontend@1).")),
        run::RESUME => {
            d.clear_ephemeral_breakpoints();
            if let Some(m) = m {
                d.hw_events.clear_raster_stop(m);
            }
            request = "resume";
        }
        run::STEP => {
            if argument < 1 {
                return Err(refused(status::BAD_ARGUMENT, "Step count must be at least 1."));
            }
            d.clear_ephemeral_breakpoints();
            let registry = halting(d, &core, processor)?;
            registry.arm_step(int32(argument, "count")?);
        }
        run::STEP_OVER | run::STEP_OUT => {
            let p = processor_of(d, &core, processor)?;
            halting(d, &core, processor)?;
            let has_stack = d.halts() && p.is_none_or(|i| i == 0);
            let Some(depth) = (if has_stack { d.call_stack().map(|s| s.depth()) } else { None }) else {
                return Err(not_supported("This core does not report a call stack, so stepping over or out has no depth to measure against."));
            };
            let depth = if op == run::STEP_OVER { depth } else { depth - 1 };
            if depth < 0 {
                return Err(refused(status::BAD_ARGUMENT, "Already at the outermost frame - nothing to step out of."));
            }
            d.clear_ephemeral_breakpoints();
            if !halting(d, &core, processor)?.arm_step_to_depth(depth) {
                return Err(not_supported("This core's breakpoints are not told its call stack, so they cannot step to a depth."));
            }
        }
        run::TO_ADDRESS => {
            let registry = halting(d, &core, processor)?;
            if !(i32::MIN as i64..=u32::MAX as i64).contains(&argument) {
                return Err(refused(status::BAD_ARGUMENT, format!("{argument} is not a 32-bit address")));
            }
            let at = argument as u32 as i32;
            result = registry.arm_run_to_address(at) as i64;
        }
        run::TO_INTERRUPT => {
            let Some(kind) = CallKind::from_number(argument).filter(|_| (1..=4).contains(&argument)) else {
                return Err(not_supported(format!("no interrupt kind {argument}")));
            };
            if !halting(d, &core, processor)?.arm_run_to_interrupt(kind) {
                return Err(refused(status::BAD_ARGUMENT, "This core cannot run to that interrupt."));
            }
        }
        run::TO_SCANLINE => {
            let scanline = int32(argument, "scanline")?;
            if let Some(m) = m.filter(|m| m.library().claims(caps::DEBUG_EVENTS)) {
                d.hw_events
                    .arm_raster_stop(m, scanline, raster::NONE)
                    .map_err(|(code, w)| map_core_status(code, w))?;
            } else {
                let registry = halting(d, &core, processor)?;
                registry.arm_run_to_scanline(scanline);
            }
        }
        run::TO_FRAME => halting(d, &core, processor)?.arm_run_to_frame(argument),
        run::TO_DOT => {
            let scanline = (argument >> 32) as i32;
            let dot = (argument as u32) as i32;
            let Some(m) = m else { return Err(refused(status::NO_SESSION, "the session has no machine")) };
            if !m.library().claims(caps::DEBUG_EVENTS) {
                return Err(not_supported("This core does not support raster dot stepping."));
            }
            if dot < 0 || (scanline < 0 && scanline != raster::ANY) {
                return Err(refused(status::BAD_ARGUMENT, format!("invalid raster dot target ({scanline}, {dot})")));
            }
            d.hw_events
                .arm_raster_stop(m, scanline, dot)
                .map_err(|(code, w)| map_core_status(code, w))?;
        }
        _ => return Err(not_supported(format!("no run-control op {op}"))),
    }
    c.s.provider.raise(request);
    Ok(result)
}

/// Run control as the runtime answers it, `ManagedSession.RunControl`: pause and resume hold the session, the rest are
/// armed by the provider and let the next frame run; a `run` event says which.
pub fn run_control(c: &Call, op: u32, processor: u32, argument: i64) -> Answer<i64> {
    c.change(|e, run| {
        let (said, result) = match op {
            run::PAUSE => {
                run.paused = true;
                ("paused", 0)
            }
            run::RESUME => {
                let result = own_run_control(c, e, op, processor, argument)?;
                run.paused = false;
                run.halted = false;
                ("resumed", result)
            }
            run::STEP | run::STEP_OVER | run::STEP_OUT => {
                let result = own_run_control(c, e, op, processor, argument)?;
                run.run_requested = true;
                ("stepped", result)
            }
            _ => {
                let result = own_run_control(c, e, op, processor, argument)?;
                if op == run::TO_FRAME && !e.claims(emusen_native::core::sys::caps::DEBUG) {
                    run.hold_at_frame = argument;
                }
                run.paused = false;
                run.run_requested = true;
                ("resumed", result)
            }
        };
        c.s.events.raise(c.s.id, crate::abi::EVENT_RUN, "run", |j| {
            j.str("op", said);
        });
        Ok(result)
    })
}

/// `{"requested","last_break",…}`, `HaltState`.
pub fn halt_state(c: &Call, processor: u32) -> Answer<Vec<u8>> {
    c.target()?;
    c.read(|e, _| {
        let core = e.name.clone();
        let p = processor_of(&e.debug.d, &core, processor)?;
        let requested = c.s.provider.last_request();
        let b = e.debug.d.registry_of(p).ok_or_else(|| not_supported("This core has no breakpoints on that processor."))?;
        let mut j = Json::new();
        j.begin_object()
            .str("requested", &requested)
            .str("last_break", &b.last_break_reason)
            .str("last_data_break", b.last_data_break())
            .str("last_event_break", b.last_event_break())
            .bool("single_step", b.single_step_armed());
        match b.step_depth_target() {
            Some(depth) => j.int("step_depth", depth as i64),
            None => j.null("step_depth"),
        };
        j.bool("pending", b.has_pending_break()).end_object();
        Ok(j.finish().into_bytes())
    })
}

/// `[{"name","size","writable","side_effects","byte_order"}]`.
pub fn spaces(c: &Call) -> Answer<Vec<u8>> {
    c.target()?;
    c.read(|e, _| {
        let (d, m) = dm(e);
        let mut j = Json::new();
        j.begin_array();
        for s in m.map(|m| d.spaces(m)).unwrap_or_default() {
            let order = if s.big_endian { "big" } else { "little" };
            j.begin_object().str("name", &s.name).int("size", s.size as i64).bool("writable", s.writable).bool("side_effects", s.side_effects).str("byte_order", order).end_object();
        }
        j.end_array();
        Ok(j.finish().into_bytes())
    })
}

/// `len` bytes from `address` of a space into `into`, read in bulk with one cheat refresh.
pub fn space_read(c: &Call, name: Raw, address: u32, into: &mut [u8]) -> Answer<()> {
    let name = name.text()?;
    c.target()?;
    c.read(|e, _| {
        let (d, m) = dm(e);
        let canonical = space(d, m.as_deref(), name)?;
        let Some(m) = m else { return Ok(()) };
        d.space_read_bulk(m, &canonical, address as i32, into);
        Ok(())
    })
}

/// `data` written at `address`, refused for a space that cannot be written.
pub fn space_write(c: &Call, name: Raw, address: u32, data: Raw) -> Answer<i64> {
    c.change(|e, _| {
        let (name, data) = (name.text()?, data.bytes()?);
        c.target()?;
        let (d, m) = dm(e);
        let canonical = space(d, m.as_deref(), name)?;
        let Some(m) = m else { return Ok(0) };
        if !d.spaces(m).iter().any(|s| s.name == canonical && s.writable) {
            return Err(refused(status::READ_ONLY, format!("{canonical} is read-only on this core.")));
        }
        let at = address as i32;
        for (i, b) in data.iter().enumerate() {
            d.space_write(m, &canonical, at.wrapping_add(i as i32), *b);
        }
        Ok(0)
    })
}

/// `{"space","offset","addressable"}`; ABSENT where the core does not say.
pub fn resolve_physical(c: &Call, address: u32) -> Answer<Vec<u8>> {
    c.target()?;
    c.read(|e, _| {
        let (d, m) = dm(e);
        let absent = || refused(status::ABSENT, "This core does not report what that address decodes to.");
        let (space, offset, addressable) = m.and_then(|m| d.resolve_physical(m, address as i32)).ok_or_else(absent)?;
        let mut j = Json::new();
        j.begin_object().str("space", &space).int("offset", offset as i64).bool("addressable", addressable).end_object();
        Ok(j.finish().into_bytes())
    })
}

/// `[{"index","name","description","can_halt","code_space","coverage","call_stack","registers","writable_registers","pc"}]`.
pub fn processors(c: &Call) -> Answer<Vec<u8>> {
    c.target()?;
    c.read(|e, _| {
        let (d, m) = dm(e);
        let writable = m.as_deref().is_some_and(|m| m.library().claims(caps::DEBUG_SET_REGISTER));
        let mut j = Json::new();
        j.begin_array();
        for (i, p) in d.processors().iter().enumerate() {
            j.begin_object().int("index", i as i64).str("name", &p.name).str("description", &p.description).bool("can_halt", p.can_halt);
            j.str_or_null("code_space", p.code_space.as_deref()).bool("coverage", p.coverage).bool("call_stack", p.call_stack).bool("registers", true).bool("writable_registers", writable);
            match (&m, p.has_pc) {
                (Some(m), true) => j.int("pc", d.program_counter(m, i) as u32 as i64),
                _ => j.null("pc"),
            };
            j.end_object();
        }
        j.end_array();
        Ok(j.finish().into_bytes())
    })
}

/// A processor's registers as its snapshot shows them, `[{"name","value","bits"}]`.
pub fn registers(c: &Call, processor: u32) -> Answer<Vec<u8>> {
    c.target()?;
    c.read(|e, _| {
        let core = e.name.clone();
        let d = &e.debug.d;
        let set = Set::Processor(processor_of(d, &core, processor)?.unwrap_or(0));
        let mut j = Json::new();
        registers_json(&mut j, &d.registers(set));
        Ok(j.finish().into_bytes())
    })
}

fn check_register_width(reg_name: &str, bits: i32, value: u64) -> Answer<()> {
    let max = if bits <= 0 || bits >= 64 { u64::MAX } else { (1u64 << bits) - 1 };
    if value > max {
        return Err(refused(status::BAD_ARGUMENT, format!("{reg_name} is {bits}-bit, so 0x{value:X} does not fit (max 0x{max:X}).")));
    }
    Ok(())
}

/// Writes a CPU register (`processor < 256` or `PROCESSOR_SESSION`) or hardware unit register (`processor >= 256`).
pub fn set_register(c: &Call, processor: u32, name: Raw, value: u64) -> Answer<i64> {
    c.change(|e, _| {
        let name = name.text()?;
        c.target()?;
        let core = e.name.clone();
        let (d, m) = dm(e);
        let target_name = name.unwrap_or("");
        if processor != PROCESSOR_SESSION && processor >= 256 {
            let Some(u) = d.info().units.iter().find(|u| u.id == processor).cloned() else {
                return Err(refused(status::NO_SUCH_ID, format!("No hardware unit with id {processor}.")));
            };
            let Some((reg_idx, (reg_name, bits))) = u.registers.iter().enumerate().find(|(_, (r, _))| r.eq_ignore_ascii_case(target_name)) else {
                return Err(refused(status::NO_SUCH_ID, format!("{} has no register named '{target_name}'.", u.name)));
            };
            check_register_width(reg_name, *bits, value)?;
            let Some(m) = m else { return Err(refused(status::NO_SESSION, "the session has no machine")) };
            if !m.library().claims(caps::DEBUG_SET_REGISTER) {
                return Err(not_supported(format!("{} reports its unit registers but this core cannot write them.", u.name)));
            }
            d.set_register(m, processor, reg_idx as u32, value)
                .map_err(|(code, w)| map_core_status(code, w))?;
            return Ok(0);
        }
        let cpus = d.processors();
        if cpus.is_empty() {
            return Err(not_supported(format!("{core} publishes no debug CPUs, so it has no writable registers.")));
        }
        let i = processor_of(d, &core, processor)?.unwrap_or(0);
        let cpu = &cpus[i];
        let proc_info = d.info().processors.get(i).cloned();
        let Some((reg_idx, (reg_name, bits))) = proc_info
            .as_ref()
            .and_then(|p| p.registers.iter().enumerate().find(|(_, (r, _))| r.eq_ignore_ascii_case(target_name)))
        else {
            return Err(refused(status::NO_SUCH_ID, format!("{} has no register named '{target_name}'.", cpu.name)));
        };
        check_register_width(reg_name, *bits, value)?;
        let Some(m) = m else { return Err(refused(status::NO_SESSION, "the session has no machine")) };
        if !m.library().claims(caps::DEBUG_SET_REGISTER) {
            return Err(not_supported(format!("{} reports its registers but this core cannot write them.", cpu.name)));
        }
        let proc_id = proc_info.map_or(i as u32, |p| p.id);
        d.set_register(m, proc_id, reg_idx as u32, value)
            .map_err(|(code, w)| map_core_status(code, w))?;
        Ok(0)
    })
}

fn parse_disasm_hints(hints: Option<&str>) -> Answer<u32> {
    let Some(h) = hints else { return Ok(0) };
    let parsed = args::parse(h.as_bytes())?;
    let Value::Array(items) = &parsed else {
        return Err(refused(status::BAD_ARGUMENT, "hints must be a JSON array of strings"));
    };
    let mut flags = 0u32;
    for item in items {
        let Some(word) = args::element_string(item)? else { continue };
        match word.trim().to_ascii_lowercase().as_str() {
            "" | "auto" => {}
            "m8" => flags |= disasm_flag::M8,
            "m16" => flags |= disasm_flag::M16,
            "x8" => flags |= disasm_flag::X8,
            "x16" => flags |= disasm_flag::X16,
            "emu" => flags |= disasm_flag::EMU,
            "arm" => flags |= disasm_flag::ARM,
            "thumb" => flags |= disasm_flag::THUMB,
            "mips64" => flags |= disasm_flag::MIPS64,
            other => return Err(refused(status::BAD_ARGUMENT, format!("unknown disassembly hint '{other}'"))),
        }
    }
    Ok(flags)
}

/// `[{"address","bytes","mnemonic","operands","reference"}]` over a space, the processor's code space when none is named.
pub fn disassemble(c: &Call, processor: u32, space_name: Raw, address: u32, count: u32, hints: Raw) -> Answer<Vec<u8>> {
    let (space_name, hints) = (space_name.text()?, hints.text()?);
    c.target()?;
    c.read(|e, _| {
        let core = e.name.clone();
        let proc_idx = processor_of(&e.debug.d, &core, processor)?;
        let name = match space_name {
            Some(s) => s.to_string(),
            None => match proc_idx {
                Some(i) => e.debug.d.processors()[i].code_space.clone().unwrap_or_else(|| "CpuBus".to_string()),
                None => "CpuBus".to_string(),
            },
        };
        let disasm_flags = parse_disasm_hints(hints)?;
        let count = int32(count as i64, "count")?;
        let (d, m) = dm(e);
        let Some(m) = m else { return Ok(b"[]".to_vec()) };
        let listed = d
            .disassemble_processor_ex(m, proc_idx.unwrap_or(0), &name, address as i32, count, disasm_flags)
            .map_err(|(code, w)| map_core_status(code, w))?;
        let mut j = Json::new();
        j.begin_array();
        for i in &listed {
            j.begin_object().u64("address", i.address as u32 as u64).key_array("bytes");
            for b in &i.bytes {
                j.int_value(*b as i64);
            }
            j.end_array().str("mnemonic", &i.mnemonic).str("operands", &i.operands);
            match d.reference(i.address) {
                Some((kind, target)) => {
                    let word = match kind {
                        emusen_systems::debug::Reference::Call => "call",
                        emusen_systems::debug::Reference::Write => "write",
                        _ => "read",
                    };
                    j.key_object("reference").str("kind", word).u64("target", target as u32 as u64).end_object();
                }
                None => {
                    j.null("reference");
                }
            }
            j.end_object();
        }
        j.end_array();
        Ok(j.finish().into_bytes())
    })
}

/// The emulator's log switch, the process's, `DebugLogging.MasterEnabled`.
pub fn set_log(on: bool) {
    emusen_crystal_debug::watches::set_logging(on);
}

/// The switch set through a table, a change of its session.
pub fn log_switch(c: &Call, on: bool) -> Answer<i64> {
    c.change(|_, _| {
        set_log(on);
        Ok(0)
    })
}

pub fn log_status() -> i64 {
    emusen_crystal_debug::watches::logging() as i64
}

/// Run control's requests not yet drained, of the kinds asked, and how many the answer holds, `EventsPeek`.
pub fn events_peek(c: &Call, kinds: u32) -> Answer<(Vec<u8>, usize)> {
    c.target()?;
    c.s.provider.peek_runs(kinds)
}

/// The first `count` requests taken, once a buffer has held them all, `EventsTake`.
pub fn events_take(c: &Call, count: usize) {
    c.s.provider.take_runs(count);
}

/// What the runtime can open: `systems`, `Games`.
pub fn games(c: &Call) -> Answer<Vec<u8>> {
    Ok(c.rt.systems_json().into_bytes())
}

/// A session opened as this one was, its id: a game by path or a console by name, `Open`.
pub fn open(c: &Call, path: Raw, console: Raw, engine: Raw, game: bool) -> Answer<i64> {
    if c.read_only {
        return Err(refused(status::READ_ONLY, super::READ_ONLY_WORDS));
    }
    let (path, console) = if game {
        (Some(path.text()?.ok_or_else(|| refused(status::BAD_ARGUMENT, "open_game needs the game's path"))?), None)
    } else {
        (None, Some(console.text()?.ok_or_else(|| refused(status::BAD_ARGUMENT, "open_console needs the console's name"))?))
    };
    let engine = engine.text()?;
    c.target()?;
    let asked = crate::open::Asked { path, console, engine, opened: c.s.opened };
    c.rt.open(&asked).map(|id| id as i64)
}

/// A refusal of a state as the twins give it: the state's own kept, anything else a fault in its words.
fn state_refusal((status, words): (i32, String)) -> (i32, String) {
    if status == emusen_session_service::abi::status::ABSENT || status == crate::abi::status::STATE_REFUSED {
        return (status, words);
    }
    let bare = match words.split_once(": ") {
        Some((kind, rest)) if kind.ends_with("Exception") && !kind.contains(' ') => rest.to_string(),
        _ => words,
    };
    (emusen_session_service::abi::status::FAULT, bare)
}

/// The state's path: the one given, or the session's default, slot 1, `StatePath`.
fn state_path(c: &Call, given: Option<&str>) -> String {
    given.map(str::to_string).unwrap_or_else(|| c.s.state_path(&emusen_galaxia::tree::tree(), crate::saving::DEFAULT_SLOT))
}

/// A state written at a path, with its record and no picture, `StateSave`.
pub fn state_save(c: &Call, path: Raw) -> Answer<i64> {
    c.rt.with_records(|records| {
        c.change(|e, _| {
            let path = path.text()?;
            c.target()?;
            let at = state_path(c, path);
            c.s.save_in(e, &at, records, false).map_err(state_refusal)?;
            Ok(0)
        })
    })
}

/// A state loaded from a path, `StateLoad`.
pub fn state_load(c: &Call, path: Raw) -> Answer<i64> {
    c.rt.with_records(|records| {
        c.rt.with_ctx(|ctx| {
            c.change(|e, run| {
                let path = path.text()?;
                c.target()?;
                let at = state_path(c, path);
                c.s.load_in(e, run, &at, records, ctx).map_err(state_refusal)?;
                Ok(0)
            })
        })
    })
}

/// Where a state is saved when no path is given.
pub fn state_default_path(c: &Call) -> Answer<Vec<u8>> {
    c.target()?;
    Ok(state_path(c, None).into_bytes())
}

enum SearchSpec {
    Bytes(Vec<Option<u8>>),
    Relative(Vec<u8>),
}

fn parse_search_int(text: &str) -> Answer<u64> {
    let s = text.trim();
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")).or_else(|| s.strip_prefix('$')) {
        u64::from_str_radix(hex, 16).map_err(|_| refused(status::BAD_ARGUMENT, format!("invalid hex value '{text}'")))
    } else if let Ok(v) = s.parse::<i64>() {
        Ok(v as u64)
    } else {
        u64::from_str_radix(s, 16).map_err(|_| refused(status::BAD_ARGUMENT, format!("invalid integer value '{text}'")))
    }
}

fn parse_search_pattern(kind: &str, pattern: &str) -> Answer<SearchSpec> {
    match kind.trim().to_ascii_lowercase().as_str() {
        "hex" | "" => {
            let cleaned: Vec<char> = pattern.chars().filter(|c| !matches!(c, ' ' | '\t' | ',' | ':' | '-' | '_')).collect();
            if cleaned.is_empty() || cleaned.len() % 2 != 0 {
                return Err(refused(status::BAD_ARGUMENT, "hex pattern must be non-empty byte pairs (use '??' for wildcards)"));
            }
            let mut out = Vec::with_capacity(cleaned.len() / 2);
            for pair in cleaned.chunks_exact(2) {
                if pair[0] == '?' && pair[1] == '?' {
                    out.push(None);
                } else {
                    let s: String = pair.iter().collect();
                    let byte = u8::from_str_radix(&s, 16).map_err(|_| refused(status::BAD_ARGUMENT, format!("invalid hex byte '{s}'")))?;
                    out.push(Some(byte));
                }
            }
            Ok(SearchSpec::Bytes(out))
        }
        "u8" => Ok(SearchSpec::Bytes(vec![Some((parse_search_int(pattern)? & 0xFF) as u8)])),
        "u16le" => Ok(SearchSpec::Bytes((parse_search_int(pattern)? as u16).to_le_bytes().into_iter().map(Some).collect())),
        "u16be" => Ok(SearchSpec::Bytes((parse_search_int(pattern)? as u16).to_be_bytes().into_iter().map(Some).collect())),
        "u32le" => Ok(SearchSpec::Bytes((parse_search_int(pattern)? as u32).to_le_bytes().into_iter().map(Some).collect())),
        "u32be" => Ok(SearchSpec::Bytes((parse_search_int(pattern)? as u32).to_be_bytes().into_iter().map(Some).collect())),
        "ascii" | "utf8" => {
            if pattern.is_empty() {
                return Err(refused(status::BAD_ARGUMENT, "search pattern must not be empty"));
            }
            Ok(SearchSpec::Bytes(pattern.as_bytes().iter().copied().map(Some).collect()))
        }
        "relative" => {
            let bytes = pattern.as_bytes();
            if bytes.len() < 2 {
                return Err(refused(status::BAD_ARGUMENT, "relative search pattern requires at least 2 characters"));
            }
            Ok(SearchSpec::Relative(bytes.to_vec()))
        }
        other => Err(refused(status::BAD_ARGUMENT, format!("unknown search kind '{other}'"))),
    }
}

fn run_search_bytes(buf: &[u8], base_addr: u32, spec: &SearchSpec, limit: usize) -> (Vec<(u32, Vec<u8>, String)>, usize, bool) {
    let mut matches = Vec::new();
    let mut total = 0usize;
    let mut truncated = false;
    let pat_len = match spec {
        SearchSpec::Bytes(p) => p.len(),
        SearchSpec::Relative(p) => p.len(),
    };
    if pat_len == 0 || pat_len > buf.len() {
        return (matches, 0, false);
    }
    let last = buf.len() - pat_len;
    for i in 0..=last {
        let hit = match spec {
            SearchSpec::Bytes(p) => p.iter().enumerate().all(|(k, b)| b.is_none_or(|want| buf[i + k] == want)),
            SearchSpec::Relative(p) => {
                let base_b = buf[i];
                let base_p = p[0];
                (1..p.len()).all(|k| buf[i + k].wrapping_sub(base_b) == p[k].wrapping_sub(base_p))
            }
        };
        if hit {
            total += 1;
            if matches.len() < limit {
                let matched = buf[i..i + pat_len].to_vec();
                let ctx_end = (i + pat_len.max(8)).min(buf.len());
                let preview = buf[i..ctx_end].iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ");
                matches.push((base_addr.wrapping_add(i as u32), matched, preview));
            } else {
                truncated = true;
            }
        }
    }
    (matches, total, truncated)
}

/// Fast multi-mode search across a memory space: hex wildcards, integer LE/BE, ASCII/UTF-8, and relative delta search.
pub fn space_search(c: &Call, raw: Raw) -> Answer<Vec<u8>> {
    let bytes = raw.bytes()?;
    c.target()?;
    c.read(|e, _| {
        let a = args::parse(bytes)?;
        let sp_name = args::string(&a, "space")?;
        let kind = args::optional_string(&a, "kind")?.unwrap_or_else(|| "hex".to_string());
        let pattern = args::string(&a, "pattern")?;
        let spec = parse_search_pattern(&kind, &pattern)?;
        let limit = args::optional_int(&a, "limit")?.unwrap_or(512).clamp(1, 10_000) as usize;

        let (d, m) = dm(e);
        let canonical = space(d, m.as_deref(), Some(&sp_name))?;
        let Some(m) = m else { return Err(refused(status::NO_SESSION, "the session has no machine")) };
        let sp_view = d
            .spaces(m)
            .into_iter()
            .find(|s| s.name == canonical)
            .ok_or_else(|| refused(status::NO_SUCH_SPACE, format!("No memory space named '{canonical}'.")))?;
        if sp_view.side_effects {
            return Err(refused(status::BAD_ARGUMENT, format!("{canonical} has read side effects and cannot be bulk-searched.")));
        }
        let size = sp_view.size.max(0) as u64;
        let start = args::optional_int(&a, "start")?.unwrap_or(0).max(0) as u64;
        let end = args::optional_int(&a, "end")?.map_or(size, |v| (v.max(0) as u64).min(size));
        if start > end || start > size {
            return Err(refused(status::BAD_ARGUMENT, "search start exceeds end or space size"));
        }
        let len = (end - start).min(64 * 1024 * 1024) as usize;
        let mut buf = vec![0u8; len];
        d.space_read_bulk(m, &canonical, start as u32 as i32, &mut buf);
        let (hits, total, truncated) = run_search_bytes(&buf, start as u32, &spec, limit);

        let mut j = Json::new();
        j.begin_object()
            .str("space", &canonical)
            .u64("total_matches", total as u64)
            .bool("truncated", truncated)
            .key_array("matches");
        for (addr, matched, preview) in hits {
            j.begin_object().u64("address", u64::from(addr)).key_array("bytes");
            for b in matched {
                j.int_value(i64::from(b));
            }
            j.end_array().str("preview", &preview).str("context", &preview).end_object();
        }
        j.end_array().end_object();
        Ok(j.finish().into_bytes())
    })
}

#[cfg(test)]
mod search_tests {
    use super::*;

    #[test]
    fn space_search_supports_hex_wildcards_integers_ascii_and_relative() {
        let mut mem = vec![0u8; 64];
        mem[4..9].copy_from_slice(&[0xA9, 0x0F, 0x8D, 0x00, 0x21]);
        mem[16..20].copy_from_slice(&0x1234_5678u32.to_be_bytes());
        mem[24..28].copy_from_slice(b"HERO");
        mem[40..44].copy_from_slice(&[0x88, 0x85, 0x92, 0x8F]); // "HERO" shifted by +0x40

        let (hits, total, trunc) = run_search_bytes(&mem, 0, &parse_search_pattern("hex", "A9 ?? 8D 00 21").unwrap(), 10);
        assert_eq!((total, trunc, hits[0].0), (1, false, 4));

        let (hits, _, _) = run_search_bytes(&mem, 0, &parse_search_pattern("u32be", "0x12345678").unwrap(), 10);
        assert_eq!(hits[0].0, 16);

        let (hits, _, _) = run_search_bytes(&mem, 0, &parse_search_pattern("ascii", "HERO").unwrap(), 10);
        assert_eq!(hits[0].0, 24);

        let (hits, total, _) = run_search_bytes(&mem, 0, &parse_search_pattern("relative", "HERO").unwrap(), 10);
        assert_eq!(total, 2);
        assert_eq!((hits[0].0, hits[1].0), (24, 40));
    }
}
