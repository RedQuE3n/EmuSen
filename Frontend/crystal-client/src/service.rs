//! The session service, emusen.session@1, wrapped once: the table `emusen_crystal_session_service` hands out, its
//! major checked, each entry checked against the table's size before it is read, and every failure's words read with
//! the table's own last_error. The entries a front end calls are here; the debugger's are owed (EmuSen_Qt.md §1.1.1).

use crate::error::Result;
use crate::events::Event;
use crate::out::{check, copy_out, copy_out_absent, json, string, text, to_json};
use crate::raw;
use crate::runtime::Runtime;
use crate::shapes::{
    AudioPeek, CdlStatus, CountersSlice, DebugCaps, HwEventsSnapshot, HwEventsStatus, MmioRegisters, ServiceInfo, SessionCodecs, SessionId,
    SessionRow, SpaceInfo, SpaceSearchResult, SystemRow, TelemetryCounter, TelemetryPhase, TraceStatus, TraceTail, UnitInfo,
};
use serde_json::Value;
use std::ptr::NonNull;

/// True when the provider table's byte size reaches the full slot at `offset`.
#[inline]
fn table_reaches(table: *const raw::emusen_session_v1, offset: usize) -> bool {
    let size = unsafe { std::ptr::addr_of!((*table).size).read() } as usize;
    size >= offset + std::mem::size_of::<usize>()
}

/// Reads slot `$f` only after confirming the provider's table size reaches it (`EMUSEN_SESSION_HAS`).
macro_rules! slot {
    ($self:ident, $f:ident) => {{
        let t = $self.table.as_ptr();
        let offset = std::mem::offset_of!(raw::emusen_session_v1, $f);
        if table_reaches(t, offset) { unsafe { std::ptr::addr_of!((*t).$f).read() } } else { None }
    }};
}

/// True when the provider's table reaches `$f` and provides a non-null pointer (`EMUSEN_SESSION_HAS`).
macro_rules! has_entry {
    ($self:ident, $f:ident) => {
        slot!($self, $f).is_some()
    };
}

/// The table's entry `$f` when the provider's table reaches it and has it, as EMUSEN_SESSION_HAS asks.
macro_rules! entry {
    ($self:ident, $f:ident) => {{
        match slot!($self, $f) {
            Some(f) => f,
            None => {
                let words = format!("The session service's table has no {}.", stringify!($f));
                return Err(crate::error::status(raw::EMUSEN_SVC_NOT_SUPPORTED, words));
            }
        }
    }};
}

/// A session's table, or the runtime's with no game; it lives as long as the runtime, which it keeps.
pub struct SessionService {
    rt: Runtime,
    table: NonNull<raw::emusen_session_v1>,
    ctx: *mut std::ffi::c_void,
}

// The table's calls are answered on the calling thread, a change waiting for the frame boundary.
unsafe impl Send for SessionService {}
unsafe impl Sync for SessionService {}

/// session_service's flags.
pub mod flags {
    pub use crate::raw::{EMUSEN_CRYSTAL_SERVICE_NO_GAME as NO_GAME, EMUSEN_CRYSTAL_SERVICE_READ_ONLY as READ_ONLY};
}

impl Runtime {
    /// The session's emusen.session@1 table; with flags::NO_GAME and session 0, the runtime's with no game.
    pub fn session_service(&self, session: SessionId, flags: u32) -> Result<SessionService> {
        let table = unsafe { self.lib().emusen_crystal_session_service(self.rt(), session, flags) };
        let table = NonNull::new(table as *mut raw::emusen_session_v1)
            .ok_or_else(|| crate::error::status(raw::EMUSEN_SVC_NO_SESSION, self.words()))?;
        let (version, ctx) = unsafe { ((*table.as_ptr()).version, (*table.as_ptr()).ctx) };
        if version >> 16 != raw::EMUSEN_SESSION_MAJOR {
            let words = format!(
                "The session service is version {}.{}; this program needs {}.x.",
                version >> 16,
                version & 0xffff,
                raw::EMUSEN_SESSION_MAJOR
            );
            return Err(crate::error::status(raw::EMUSEN_SVC_NOT_SUPPORTED, words));
        }
        Ok(SessionService { rt: self.clone(), table, ctx })
    }
}

impl SessionService {
    /// The words for the last failing call of the table on this thread.
    fn words(&self) -> String {
        let t = self.table.as_ptr();
        match unsafe { std::ptr::addr_of!((*t).last_error).read() } {
            Some(f) => copy_out(|o, l| unsafe { f(self.ctx, o, l) }, String::new)
                .ok()
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .unwrap_or_default(),
            None => String::new(),
        }
    }

    fn status(&self, n: i64) -> Result<i64> {
        check(n, || self.words())
    }

    fn read(&self, call: impl FnMut(*mut u8, usize) -> i64) -> Result<Vec<u8>> {
        copy_out(call, || self.words())
    }

    fn read_absent(&self, call: impl FnMut(*mut u8, usize) -> i64) -> Result<Option<Vec<u8>>> {
        copy_out_absent(call, || self.words())
    }

    /// The runtime the table belongs to.
    pub fn runtime(&self) -> &Runtime {
        &self.rt
    }

    /// Borrowed `emusen_session_v1` table pointer, valid for the lifetime of this service handle.
    pub fn raw_session_services(&self) -> *const raw::emusen_session_v1 {
        self.table.as_ptr()
    }

    /// The table's own sessions: its session, or none for the table with no game.
    pub fn sessions(&self) -> Result<Vec<SessionRow>> {
        let f = entry!(self, sessions);
        json("sessions", &self.read(|o, l| unsafe { f(self.ctx, o, l) })?)
    }

    /// The service's reading of a session.
    pub fn info(&self, session: SessionId) -> Result<ServiceInfo> {
        let f = entry!(self, info);
        json("info", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// The raw JSON object returned by `info` (including `system`, `byte_order`, and `capabilities`).
    pub fn info_json(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, info);
        json("info", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// Memory spaces exposed by the active session.
    pub fn spaces(&self, session: SessionId) -> Result<Vec<SpaceInfo>> {
        let f = entry!(self, spaces);
        json("spaces", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// The core's own words for its session.
    pub fn summary(&self, session: SessionId) -> Result<String> {
        let f = entry!(self, summary);
        string("summary", self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// The processor's halt state as JSON.
    pub fn halt_state(&self, session: SessionId, processor: u32) -> Result<Value> {
        let f = entry!(self, halt_state);
        json("halt_state", &self.read(|o, l| unsafe { f(self.ctx, session, processor, o, l) })?)
    }

    /// Memory spaces exposed by the session as JSON.
    pub fn spaces_json(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, spaces);
        json("spaces", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// `out.len()` bytes of a space by its name from `address`, as the space reads any address.
    pub fn space_read(&self, session: SessionId, space: &str, address: u32, out: &mut [u8]) -> Result<()> {
        let f = entry!(self, space_read);
        self.status(unsafe { f(self.ctx, session, space.as_ptr(), space.len(), address, out.as_mut_ptr(), out.len()) }).map(drop)
    }

    /// Writes `data` bytes into `space` starting at `address`.
    pub fn space_write(&self, session: SessionId, space: &str, address: u32, data: &[u8]) -> Result<()> {
        let f = entry!(self, space_write);
        self.status(unsafe { f(self.ctx, session, space.as_ptr(), space.len(), address, data.as_ptr(), data.len()) }.into()).map(drop)
    }

    /// Decodes a main-bus address to physical space/offset; `None` when absent.
    pub fn resolve_physical(&self, session: SessionId, address: u32) -> Result<Option<Value>> {
        let f = entry!(self, resolve_physical);
        self.read_absent(|o, l| unsafe { f(self.ctx, session, address, o, l) })?
            .map(|b| json("resolve_physical", &b))
            .transpose()
    }

    /// Processors exposed by the session as JSON.
    pub fn processors(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, processors);
        json("processors", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// Registers for `processor` as JSON.
    pub fn registers(&self, session: SessionId, processor: u32) -> Result<Value> {
        let f = entry!(self, registers);
        json("registers", &self.read(|o, l| unsafe { f(self.ctx, session, processor, o, l) })?)
    }

    /// Writes one register on `processor`.
    pub fn set_register(&self, session: SessionId, processor: u32, name: &str, value: u64) -> Result<()> {
        let f = entry!(self, set_register);
        self.status(unsafe { f(self.ctx, session, processor, name.as_ptr(), name.len(), value) }.into()).map(drop)
    }

    /// Disassembles `count` instructions for `processor` starting at `address`.
    pub fn disassemble(&self, session: SessionId, processor: u32, space: Option<&str>, address: u32, count: u32, hints: Option<&Value>) -> Result<Value> {
        let f = entry!(self, disassemble);
        let (sp, spl) = text(space);
        let hints_json = hints.map(to_json);
        let (hp, hpl) = hints_json.as_deref().map_or((std::ptr::null(), 0), |b| (b.as_ptr(), b.len()));
        json("disassemble", &self.read(|o, l| unsafe { f(self.ctx, session, processor, sp, spl, address, count, hp, hpl, o, l) })?)
    }

    /// Disassembles `count` instructions with optional mode hint strings (`m8`, `m16`, `x8`, `x16`, `emu`, `arm`, `thumb`, `mips64`).
    pub fn disassemble_ex(&self, session: SessionId, processor: u32, space: Option<&str>, address: u32, count: u32, hints: &[&str]) -> Result<Value> {
        let clean: Vec<&str> = hints.iter().copied().filter(|h| !h.is_empty() && !h.eq_ignore_ascii_case("auto")).collect();
        let val = (!clean.is_empty()).then(|| serde_json::json!(clean));
        self.disassemble(session, processor, space, address, count, val.as_ref())
    }

    /// Adds a code breakpoint from a JSON spec; returns its id.
    pub fn bp_add(&self, session: SessionId, processor: u32, spec: &Value) -> Result<i64> {
        let f = entry!(self, bp_add);
        let bytes = to_json(spec);
        self.status(unsafe { f(self.ctx, session, processor, bytes.as_ptr(), bytes.len()) })
    }

    /// Adds a data breakpoint from a JSON spec; returns its id.
    pub fn bp_add_data(&self, session: SessionId, processor: u32, spec: &Value) -> Result<i64> {
        let f = entry!(self, bp_add_data);
        let bytes = to_json(spec);
        self.status(unsafe { f(self.ctx, session, processor, bytes.as_ptr(), bytes.len()) })
    }

    /// Enables or disables a breakpoint by id.
    pub fn bp_set_enabled(&self, session: SessionId, processor: u32, id: u32, enabled: bool) -> Result<()> {
        let f = entry!(self, bp_set_enabled);
        self.status(unsafe { f(self.ctx, session, processor, id, enabled as u32) }.into()).map(drop)
    }

    /// Removes a breakpoint by id.
    pub fn bp_remove(&self, session: SessionId, processor: u32, id: u32) -> Result<()> {
        let f = entry!(self, bp_remove);
        self.status(unsafe { f(self.ctx, session, processor, id) }.into()).map(drop)
    }

    /// Lists breakpoints for `processor` as JSON.
    pub fn bp_list(&self, session: SessionId, processor: u32) -> Result<Value> {
        let f = entry!(self, bp_list);
        json("bp_list", &self.read(|o, l| unsafe { f(self.ctx, session, processor, o, l) })?)
    }

    /// Reads the last `count` logpoint entries for `processor` as JSON.
    pub fn bp_log(&self, session: SessionId, processor: u32, count: u32) -> Result<Value> {
        let f = entry!(self, bp_log);
        json("bp_log", &self.read(|o, l| unsafe { f(self.ctx, session, processor, count, o, l) })?)
    }

    /// Clears recorded logpoint entries for `processor`.
    pub fn bp_log_clear(&self, session: SessionId, processor: u32) -> Result<()> {
        let f = entry!(self, bp_log_clear);
        self.status(unsafe { f(self.ctx, session, processor) }.into()).map(drop)
    }

    /// Arms or disarms a hardware breakpoint condition on `processor`.
    pub fn bp_arm_condition(&self, session: SessionId, processor: u32, name: &str, flags: u32) -> Result<()> {
        let f = entry!(self, bp_arm_condition);
        self.status(unsafe { f(self.ctx, session, processor, name.as_ptr(), name.len(), flags) }.into()).map(drop)
    }

    /// Lists available and armed hardware conditions for `processor` as JSON.
    pub fn bp_conditions(&self, session: SessionId, processor: u32) -> Result<Value> {
        let f = entry!(self, bp_conditions);
        json("bp_conditions", &self.read(|o, l| unsafe { f(self.ctx, session, processor, o, l) })?)
    }

    /// Arms a call-depth guard on `processor`; negative depth disarms it.
    pub fn bp_depth_guard(&self, session: SessionId, processor: u32, depth: i32) -> Result<()> {
        let f = entry!(self, bp_depth_guard);
        self.status(unsafe { f(self.ctx, session, processor, depth) }.into()).map(drop)
    }

    /// Adds a forbidden execution range on `processor`; returns its id.
    pub fn bp_forbid_range(&self, session: SessionId, processor: u32, address: u32, end: u32) -> Result<i64> {
        let f = entry!(self, bp_forbid_range);
        self.status(unsafe { f(self.ctx, session, processor, address, end) })
    }

    /// Arms or disarms uninitialized-read halting on `processor`.
    pub fn bp_uninitialized(&self, session: SessionId, processor: u32, space: Option<&str>, size: u32) -> Result<()> {
        let f = entry!(self, bp_uninitialized);
        let (sp, spl) = text(space);
        self.status(unsafe { f(self.ctx, session, processor, sp, spl, size) }.into()).map(drop)
    }

    /// Adds a memory watch; returns its id.
    pub fn watch_add(&self, session: SessionId, space: &str, address: u32, length: u32, kind: u32) -> Result<i64> {
        let f = entry!(self, watch_add);
        self.status(unsafe { f(self.ctx, session, space.as_ptr(), space.len(), address, length, kind) })
    }

    /// Removes a memory watch by id.
    pub fn watch_remove(&self, session: SessionId, id: u32) -> Result<()> {
        let f = entry!(self, watch_remove);
        self.status(unsafe { f(self.ctx, session, id) }.into()).map(drop)
    }

    /// Lists active memory watches as JSON.
    pub fn watch_list(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, watch_list);
        json("watch_list", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// Reads the last `count` events recorded for memory watch `id` as JSON.
    pub fn watch_events(&self, session: SessionId, id: u32, count: u32) -> Result<Value> {
        let f = entry!(self, watch_events);
        json("watch_events", &self.read(|o, l| unsafe { f(self.ctx, session, id, count, o, l) })?)
    }

    /// Reads hit-site summary counts for memory watch `id` as JSON.
    pub fn watch_summary(&self, session: SessionId, id: u32) -> Result<Value> {
        let f = entry!(self, watch_summary);
        json("watch_summary", &self.read(|o, l| unsafe { f(self.ctx, session, id, o, l) })?)
    }

    /// Clears recorded events for memory watch `id`.
    pub fn watch_clear(&self, session: SessionId, id: u32) -> Result<()> {
        let f = entry!(self, watch_clear);
        self.status(unsafe { f(self.ctx, session, id) }.into()).map(drop)
    }

    /// Adds a per-frame memory value logger; returns its id.
    pub fn framelog_add(&self, session: SessionId, space: &str, address: u32, width: u32) -> Result<i64> {
        let f = entry!(self, framelog_add);
        self.status(unsafe { f(self.ctx, session, space.as_ptr(), space.len(), address, width) })
    }

    /// Removes a per-frame memory value logger by id.
    pub fn framelog_remove(&self, session: SessionId, id: u32) -> Result<()> {
        let f = entry!(self, framelog_remove);
        self.status(unsafe { f(self.ctx, session, id) }.into()).map(drop)
    }

    /// Lists active per-frame memory value loggers as JSON.
    pub fn framelog_list(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, framelog_list);
        json("framelog_list", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// Reads the last `count` samples for frame-log entry `id` as JSON.
    pub fn framelog_samples(&self, session: SessionId, id: u32, count: u32) -> Result<Value> {
        let f = entry!(self, framelog_samples);
        json("framelog_samples", &self.read(|o, l| unsafe { f(self.ctx, session, id, count, o, l) })?)
    }

    /// Clears recorded samples for frame-log entry `id`.
    pub fn framelog_clear(&self, session: SessionId, id: u32) -> Result<()> {
        let f = entry!(self, framelog_clear);
        self.status(unsafe { f(self.ctx, session, id) }.into()).map(drop)
    }

    /// Executes a `EMUSEN_SESSION_COVERAGE_*` operation on `processor`.
    pub fn coverage_op(&self, session: SessionId, processor: u32, op: u32, args: &[u8]) -> Result<Vec<u8>> {
        let f = entry!(self, coverage_op);
        self.read(|o, l| unsafe { f(self.ctx, session, processor, op, args.as_ptr(), args.len(), o, l) })
    }

    /// Reads execution coverage status for `processor` as JSON.
    pub fn coverage_status(&self, session: SessionId, processor: u32) -> Result<Value> {
        json("coverage_status", &self.coverage_op(session, processor, raw::EMUSEN_SESSION_COVERAGE_STATUS, b"{}")?)
    }

    /// Queries coverage statistics and executed addresses over `[address, address + length)`.
    pub fn coverage_query(&self, session: SessionId, processor: u32, address: u32, length: u32, limit: Option<u32>) -> Result<Value> {
        let spec = match limit {
            Some(lim) => serde_json::json!({ "address": address, "length": length, "limit": lim }),
            None => serde_json::json!({ "address": address, "length": length }),
        };
        json("coverage_query", &self.coverage_op(session, processor, raw::EMUSEN_SESSION_COVERAGE_QUERY, to_json(&spec).as_bytes())?)
    }

    /// Arms or disarms execution coverage recording for `processor`.
    pub fn coverage_set_armed(&self, session: SessionId, processor: u32, armed: bool) -> Result<()> {
        let op = if armed { raw::EMUSEN_SESSION_COVERAGE_ARM } else { raw::EMUSEN_SESSION_COVERAGE_DISARM };
        self.coverage_op(session, processor, op, b"{}").map(drop)
    }

    /// Clears execution coverage data for `processor`.
    pub fn coverage_clear(&self, session: SessionId, processor: u32) -> Result<()> {
        self.coverage_op(session, processor, raw::EMUSEN_SESSION_COVERAGE_CLEAR, b"{}").map(drop)
    }

    /// Snapshots a coverage mark baseline for `processor`.
    pub fn coverage_mark(&self, session: SessionId, processor: u32) -> Result<()> {
        self.coverage_op(session, processor, raw::EMUSEN_SESSION_COVERAGE_MARK, b"{}").map(drop)
    }

    /// Clears the saved coverage mark baseline for `processor`.
    pub fn coverage_clear_mark(&self, session: SessionId, processor: u32) -> Result<()> {
        self.coverage_op(session, processor, raw::EMUSEN_SESSION_COVERAGE_CLEAR_MARK, b"{}").map(drop)
    }

    /// Lists addresses executed since the saved coverage mark as JSON.
    pub fn coverage_new_since_mark(&self, session: SessionId, processor: u32, address: u32, length: u32, limit: Option<u32>) -> Result<Value> {
        let spec = match limit {
            Some(lim) => serde_json::json!({ "address": address, "length": length, "limit": lim }),
            None => serde_json::json!({ "address": address, "length": length }),
        };
        json("coverage_new_since_mark", &self.coverage_op(session, processor, raw::EMUSEN_SESSION_COVERAGE_NEW_SINCE_MARK, to_json(&spec).as_bytes())?)
    }

    /// Lists discovered coverage entry points for `processor` as JSON.
    pub fn coverage_entry_points(&self, session: SessionId, processor: u32, limit: Option<u32>) -> Result<Value> {
        let spec = match limit {
            Some(lim) => serde_json::json!({ "limit": lim }),
            None => serde_json::json!({}),
        };
        json("coverage_entry_points", &self.coverage_op(session, processor, raw::EMUSEN_SESSION_COVERAGE_ENTRY_POINTS, to_json(&spec).as_bytes())?)
    }

    /// Executes a `EMUSEN_SESSION_PROFILE_*` operation on `processor`.
    pub fn profile_op(&self, session: SessionId, processor: u32, op: u32, args: &Value) -> Result<Vec<u8>> {
        let f = entry!(self, profile_op);
        let bytes = to_json(args);
        self.read(|o, l| unsafe { f(self.ctx, session, processor, op, bytes.as_ptr(), bytes.len(), o, l) })
    }

    /// Reads exclusive profiler status for `processor` as JSON.
    pub fn profile_status(&self, session: SessionId, processor: u32) -> Result<Value> {
        json("profile_status", &self.profile_op(session, processor, raw::EMUSEN_SESSION_PROFILE_STATUS, &serde_json::json!({}))?)
    }

    /// Reads hottest profiled functions for `processor` as JSON.
    pub fn profile_hottest(&self, session: SessionId, processor: u32, limit: Option<u32>) -> Result<Value> {
        let spec = match limit {
            Some(lim) => serde_json::json!({ "limit": lim }),
            None => serde_json::json!({}),
        };
        json("profile_hottest", &self.profile_op(session, processor, raw::EMUSEN_SESSION_PROFILE_HOTTEST, &spec)?)
    }

    /// Arms or disarms exclusive profiling for `processor`.
    pub fn profile_set_armed(&self, session: SessionId, processor: u32, armed: bool) -> Result<()> {
        let op = if armed { raw::EMUSEN_SESSION_PROFILE_ARM } else { raw::EMUSEN_SESSION_PROFILE_DISARM };
        self.profile_op(session, processor, op, &serde_json::json!({})).map(drop)
    }

    /// Clears accumulated exclusive profiler counts for `processor`.
    pub fn profile_clear(&self, session: SessionId, processor: u32) -> Result<()> {
        self.profile_op(session, processor, raw::EMUSEN_SESSION_PROFILE_CLEAR, &serde_json::json!({})).map(drop)
    }

    /// Resets the tracked call stack for `processor`.
    pub fn profile_reset_stack(&self, session: SessionId, processor: u32) -> Result<()> {
        self.profile_op(session, processor, raw::EMUSEN_SESSION_PROFILE_RESET_STACK, &serde_json::json!({})).map(drop)
    }

    /// Adds a single-byte memory freeze; returns its id.
    pub fn freeze_add(&self, session: SessionId, space: &str, address: u32, value: u32) -> Result<i64> {
        let f = entry!(self, freeze_add);
        self.status(unsafe { f(self.ctx, session, space.as_ptr(), space.len(), address, value) })
    }

    /// Adds a 1-, 2-, or 4-byte memory freeze; falls back to byte freezes on pre-1.4 tables.
    pub fn freeze_add_wide(&self, session: SessionId, space: &str, address: u32, value: u64, width: u32, big_endian: bool) -> Result<i64> {
        if let Some(f) = slot!(self, freeze_add_wide) {
            return self.status(unsafe {
                f(self.ctx, session, space.as_ptr(), space.len(), address, value, width, u32::from(big_endian))
            });
        }
        let max = match width {
            1 => 0xFF,
            2 => 0xFFFF,
            4 => 0xFFFF_FFFF,
            _ => return Err(crate::error::status(raw::EMUSEN_SVC_BAD_ARGUMENT, "freeze width must be 1, 2, or 4".into())),
        };
        if value > max {
            return Err(crate::error::status(raw::EMUSEN_SVC_BAD_ARGUMENT, "freeze value exceeds width".into()));
        }
        let mut ids = Vec::with_capacity(width as usize);
        for i in 0..width {
            let shift = if big_endian { 8 * (width - 1 - i) } else { 8 * i };
            let byte = ((value >> shift) & 0xFF) as u32;
            match self.freeze_add(session, space, address.wrapping_add(i), byte) {
                Ok(id) => ids.push(id),
                Err(err) => {
                    for prev in ids {
                        let _ = self.freeze_remove(session, prev as u32);
                    }
                    return Err(err);
                }
            }
        }
        Ok(ids[0])
    }

    /// Removes a memory freeze by id.
    pub fn freeze_remove(&self, session: SessionId, id: u32) -> Result<()> {
        let f = entry!(self, freeze_remove);
        self.status(unsafe { f(self.ctx, session, id) }.into()).map(drop)
    }

    /// Lists active memory freezes as JSON.
    pub fn freeze_list(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, freeze_list);
        json("freeze_list", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// Clears all active memory freezes.
    pub fn freeze_clear(&self, session: SessionId) -> Result<()> {
        let f = entry!(self, freeze_clear);
        self.status(unsafe { f(self.ctx, session) }.into()).map(drop)
    }

    /// Adds or replaces a symbol label at `address`.
    pub fn label_add(&self, session: SessionId, address: u32, name: &str, comment: Option<&str>) -> Result<()> {
        let f = entry!(self, label_add);
        let (cp, cpl) = text(comment);
        self.status(unsafe { f(self.ctx, session, address, name.as_ptr(), name.len(), cp, cpl) }.into()).map(drop)
    }

    /// Removes a symbol label by `name`, or by `address` when `name` is `None`.
    pub fn label_remove(&self, session: SessionId, name: Option<&str>, address: u32) -> Result<()> {
        let f = entry!(self, label_remove);
        let (np, npl) = text(name);
        self.status(unsafe { f(self.ctx, session, np, npl, address) }.into()).map(drop)
    }

    /// Lists all symbol labels as JSON.
    pub fn label_list(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, label_list);
        json("label_list", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// Looks up the symbol label at `address`; `None` when absent.
    pub fn label_at(&self, session: SessionId, address: u32) -> Result<Option<Value>> {
        let f = entry!(self, label_at);
        self.read_absent(|o, l| unsafe { f(self.ctx, session, address, o, l) })?
            .map(|b| json("label_at", &b))
            .transpose()
    }

    /// Loads labels from label-file text; returns `{"added","errors"}`.
    pub fn label_load(&self, session: SessionId, text: &str) -> Result<Value> {
        let f = entry!(self, label_load);
        json("label_load", &self.read(|o, l| unsafe { f(self.ctx, session, text.as_ptr(), text.len(), o, l) })?)
    }

    /// Exports labels as label-file text.
    pub fn label_save(&self, session: SessionId) -> Result<String> {
        let f = entry!(self, label_save);
        string("label_save", self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// Clears all symbol labels.
    pub fn label_clear(&self, session: SessionId) -> Result<()> {
        let f = entry!(self, label_clear);
        self.status(unsafe { f(self.ctx, session) }.into()).map(drop)
    }

    /// Call stack frames for `processor` as JSON.
    pub fn call_stack(&self, session: SessionId, processor: u32, count: u32) -> Result<Value> {
        let f = entry!(self, call_stack);
        json("call_stack", &self.read(|o, l| unsafe { f(self.ctx, session, processor, count, o, l) })?)
    }

    /// DMA channels as JSON.
    pub fn dma_channels(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, dma_channels);
        json("dma_channels", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// Interrupt vectors as JSON.
    pub fn vectors(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, vectors);
        json("vectors", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// Decodes one tilemap entry at `address` in `space` as JSON.
    pub fn tilemap_entry(&self, session: SessionId, space: &str, address: u32) -> Result<Value> {
        let f = entry!(self, tilemap_entry);
        json("tilemap_entry", &self.read(|o, l| unsafe { f(self.ctx, session, space.as_ptr(), space.len(), address, o, l) })?)
    }

    /// Decodes one 8x8 tile's 64 palette indices at `address` in `space`.
    pub fn tile_pixels(&self, session: SessionId, space: &str, address: u32, bpp: u32) -> Result<Vec<u8>> {
        let f = entry!(self, tile_pixels);
        self.read(|o, l| unsafe { f(self.ctx, session, space.as_ptr(), space.len(), address, bpp, o, l) })
    }

    /// Active sprites table as JSON.
    pub fn sprites(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, sprites);
        json("sprites", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// Active palettes as JSON.
    pub fn palettes(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, palettes);
        json("palettes", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// Evaluates an expression against `processor` as JSON.
    pub fn evaluate(&self, session: SessionId, processor: u32, expr: &str) -> Result<Value> {
        let f = entry!(self, evaluate);
        json("evaluate", &self.read(|o, l| unsafe { f(self.ctx, session, processor, expr.as_ptr(), expr.len(), o, l) })?)
    }

    /// Lists expression symbol names for `processor`, optionally filtered by substring.
    pub fn symbols(&self, session: SessionId, processor: u32, filter: Option<&str>) -> Result<Value> {
        let f = entry!(self, symbols);
        let (fp, fpl) = text(filter);
        json("symbols", &self.read(|o, l| unsafe { f(self.ctx, session, processor, fp, fpl, o, l) })?)
    }

    /// Packed tile sheet `[w_le, h_le, rgba...]`; empty or 0x0 if unexposed.
    pub fn tile_sheet(&self, session: SessionId) -> Result<Option<Vec<u8>>> {
        let f = entry!(self, tile_sheet);
        self.read_absent(|o, l| unsafe { f(self.ctx, session, o, l) })
    }

    /// Packed palette swatch `[w_le, h_le, rgba...]`; empty or 0x0 if unexposed.
    pub fn palette_swatch(&self, session: SessionId) -> Result<Option<Vec<u8>>> {
        let f = entry!(self, palette_swatch);
        self.read_absent(|o, l| unsafe { f(self.ctx, session, o, l) })
    }

    /// Audio peek buffer: sample rate `u32` followed by `i16` samples.
    pub fn audio_peek(&self, session: SessionId) -> Result<Option<Vec<u8>>> {
        let f = entry!(self, audio_peek);
        self.read_absent(|o, l| unsafe { f(self.ctx, session, o, l) })
    }

    /// Decoded `audio_peek` sample rate and PCM samples; `None` when absent or shorter than the header.
    pub fn audio_peek_samples(&self, session: SessionId) -> Result<Option<AudioPeek>> {
        let Some(bytes) = self.audio_peek(session)? else { return Ok(None) };
        if bytes.len() < 4 {
            return Ok(None);
        }
        let sample_rate = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let samples = bytes[4..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
        Ok(Some(AudioPeek { sample_rate, samples }))
    }

    /// Run control, EMUSEN_SESSION_RUN_*; 0, or RUN_TO_ADDRESS's breakpoint id.
    pub fn run_control(&self, session: SessionId, op: u32, processor: u32, argument: i64) -> Result<i64> {
        let f = entry!(self, run_control);
        self.status(unsafe { f(self.ctx, session, op, processor, argument) })
    }

    /// Steps execution until the raster reaches `scanline`.
    pub fn run_to_scanline(&self, session: SessionId, processor: u32, scanline: i32) -> Result<i64> {
        self.run_control(session, raw::EMUSEN_SESSION_RUN_TO_SCANLINE, processor, i64::from(scanline))
    }

    /// Steps execution until the raster reaches `(scanline, dot)` (use `-2` for any scanline, v1.7+).
    pub fn run_to_dot(&self, session: SessionId, processor: u32, scanline: i32, dot: i32) -> Result<i64> {
        let arg = (i64::from(scanline) << 32) | i64::from(dot as u32);
        self.run_control(session, raw::EMUSEN_SESSION_RUN_TO_DOT, processor, arg)
    }

    /// Executes an `EMUSEN_SESSION_COUNTERS_*` operation.
    pub fn counters_op(&self, session: SessionId, op: u32, args: &Value) -> Result<Vec<u8>> {
        let f = entry!(self, counters_op);
        let bytes = to_json(args);
        self.read(|o, l| unsafe { f(self.ctx, session, op, bytes.as_ptr(), bytes.len(), o, l) })
    }

    /// Arms access counters on `space` (optional explicit byte `size`).
    pub fn counters_arm(&self, session: SessionId, space: &str, size: Option<u32>) -> Result<()> {
        let args = match size {
            Some(sz) => serde_json::json!({ "space": space, "size": sz }),
            None => serde_json::json!({ "space": space }),
        };
        self.counters_op(session, raw::EMUSEN_SESSION_COUNTERS_ARM, &args).map(drop)
    }

    /// Disarms memory access counters.
    pub fn counters_disarm(&self, session: SessionId) -> Result<()> {
        self.counters_op(session, raw::EMUSEN_SESSION_COUNTERS_DISARM, &serde_json::json!({})).map(drop)
    }

    /// Clears recorded memory access counters.
    pub fn counters_clear(&self, session: SessionId) -> Result<()> {
        self.counters_op(session, raw::EMUSEN_SESSION_COUNTERS_CLEAR, &serde_json::json!({})).map(drop)
    }

    /// Reads memory access counter status as JSON.
    pub fn counters_status(&self, session: SessionId) -> Result<Value> {
        json("counters_status", &self.counters_op(session, raw::EMUSEN_SESSION_COUNTERS_STATUS, &serde_json::json!({}))?)
    }

    /// Reads a viewport heat-map slice of read/write/execute counts and frame recency ages (`COUNTERS_SLICE`, v1.7+).
    pub fn counters_slice(&self, session: SessionId, address: u32, length: u32) -> Result<CountersSlice> {
        let args = serde_json::json!({ "address": address, "length": length });
        json("counters_slice", &self.counters_op(session, raw::EMUSEN_SESSION_COUNTERS_SLICE, &args)?)
    }

    /// Reads a viewport heat-map slice as raw JSON (`COUNTERS_SLICE`, v1.7+).
    pub fn counters_slice_json(&self, session: SessionId, address: u32, length: u32) -> Result<Value> {
        let args = serde_json::json!({ "address": address, "length": length });
        json("counters_slice", &self.counters_op(session, raw::EMUSEN_SESSION_COUNTERS_SLICE, &args)?)
    }

    /// A cheat op, EMUSEN_SESSION_CHEAT_*, its arguments and answer as JSON; a change that answers a number gives it.
    pub fn cheat_op(&self, session: SessionId, op: u32, args: &Value) -> Result<Value> {
        let f = entry!(self, cheat_op);
        // A change answers its id, count or 0 as the return and copies nothing, so it is called once, never asked a length.
        let number = matches!(
            op,
            raw::EMUSEN_SESSION_CHEAT_ADD
                | raw::EMUSEN_SESSION_CHEAT_POKE
                | raw::EMUSEN_SESSION_CHEAT_ROM_PATCH
                | raw::EMUSEN_SESSION_CHEAT_ENABLE
                | raw::EMUSEN_SESSION_CHEAT_DISABLE
                | raw::EMUSEN_SESSION_CHEAT_REMOVE
                | raw::EMUSEN_SESSION_CHEAT_CLEAR
                | raw::EMUSEN_SESSION_CHEAT_IMPORT
                | raw::EMUSEN_SESSION_CHEAT_FILE_WRITE
        ) || (op == raw::EMUSEN_SESSION_CHEAT_MASTER && args.get("enabled").is_some());
        let args = to_json(args);
        if number {
            let n = self.status(unsafe { f(self.ctx, session, op, args.as_ptr(), args.len(), std::ptr::null_mut(), 0) })?;
            return Ok(Value::from(n));
        }
        let bytes = self.read(|o, l| unsafe { f(self.ctx, session, op, args.as_ptr(), args.len(), o, l) })?;
        if bytes.is_empty() { Ok(Value::Null) } else { json("cheat_op", &bytes) }
    }

    /// The session's automatic and explicit codec.
    pub fn cheat_codecs(&self, session: SessionId) -> Result<SessionCodecs> {
        let f = entry!(self, cheat_codecs);
        json("cheat_codecs", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// A telemetry reading, EMUSEN_SESSION_TELEMETRY_*, as JSON.
    pub fn telemetry(&self, session: SessionId, kind: u32) -> Result<Value> {
        let f = entry!(self, telemetry);
        json("telemetry", &self.read(|o, l| unsafe { f(self.ctx, session, kind, o, l) })?)
    }

    /// Structured hardware unit register snapshots (`EMUSEN_SESSION_TELEMETRY_UNITS`, 1.6+).
    pub fn units(&self, session: SessionId) -> Result<Vec<UnitInfo>> {
        let f = entry!(self, telemetry);
        json("units", &self.read(|o, l| unsafe { f(self.ctx, session, raw::EMUSEN_SESSION_TELEMETRY_UNITS, o, l) })?)
    }

    /// Structured hardware unit register snapshots as raw JSON (`EMUSEN_SESSION_TELEMETRY_UNITS`, 1.6+).
    pub fn units_json(&self, session: SessionId) -> Result<Value> {
        self.telemetry(session, raw::EMUSEN_SESSION_TELEMETRY_UNITS)
    }

    /// Core telemetry counters (`EMUSEN_SESSION_TELEMETRY_COUNTERS`, 1.6+).
    pub fn telemetry_counters(&self, session: SessionId) -> Result<Vec<TelemetryCounter>> {
        let f = entry!(self, telemetry);
        json("telemetry_counters", &self.read(|o, l| unsafe { f(self.ctx, session, raw::EMUSEN_SESSION_TELEMETRY_COUNTERS, o, l) })?)
    }

    /// Core telemetry counters as raw JSON (`EMUSEN_SESSION_TELEMETRY_COUNTERS`, 1.6+).
    pub fn telemetry_counters_json(&self, session: SessionId) -> Result<Value> {
        self.telemetry(session, raw::EMUSEN_SESSION_TELEMETRY_COUNTERS)
    }

    /// Core frame timing phases (`EMUSEN_SESSION_TELEMETRY_PHASES`, 1.6+).
    pub fn telemetry_phases(&self, session: SessionId) -> Result<Vec<TelemetryPhase>> {
        let f = entry!(self, telemetry);
        json("telemetry_phases", &self.read(|o, l| unsafe { f(self.ctx, session, raw::EMUSEN_SESSION_TELEMETRY_PHASES, o, l) })?)
    }

    /// Core frame timing phases as raw JSON (`EMUSEN_SESSION_TELEMETRY_PHASES`, 1.6+).
    pub fn telemetry_phases_json(&self, session: SessionId) -> Result<Value> {
        self.telemetry(session, raw::EMUSEN_SESSION_TELEMETRY_PHASES)
    }

    /// The sound channels and whether each is muted, as JSON.
    pub fn audio_channels(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, audio_channels);
        json("audio_channels", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// A sound channel muted or heard.
    pub fn set_channel_muted(&self, session: SessionId, channel: u32, muted: bool) -> Result<()> {
        let f = entry!(self, set_channel_muted);
        self.status(unsafe { f(self.ctx, session, channel, muted as u32) }.into()).map(drop)
    }

    /// A state saved at `path`, or at the default path with none.
    pub fn state_save(&self, session: SessionId, path: Option<&str>) -> Result<()> {
        let f = entry!(self, state_save);
        let (p, pl) = text(path);
        self.status(unsafe { f(self.ctx, session, p, pl) }.into()).map(drop)
    }

    /// The state at `path` loaded.
    pub fn state_load(&self, session: SessionId, path: &str) -> Result<()> {
        let f = entry!(self, state_load);
        self.status(unsafe { f(self.ctx, session, path.as_ptr(), path.len()) }.into()).map(drop)
    }

    /// Where a state goes by default.
    pub fn state_default_path(&self, session: SessionId) -> Result<String> {
        let f = entry!(self, state_default_path);
        string("state_default_path", self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// The process's log switch.
    pub fn log_switch(&self, on: bool) -> Result<()> {
        let f = entry!(self, log_switch);
        self.status(unsafe { f(self.ctx, on as u32) }.into()).map(drop)
    }

    /// Whether the process's log is on.
    pub fn log_status(&self) -> Result<bool> {
        let f = entry!(self, log_status);
        self.status(unsafe { f(self.ctx) }.into()).map(|n| n == 1)
    }

    /// The table's events of `kinds`, EMUSEN_SESSION_EVENT_*, oldest first.
    pub fn events_drain(&self, session: SessionId, kinds: u32) -> Result<Vec<Event>> {
        let f = entry!(self, events_drain);
        let bytes = self.read(|o, l| unsafe { f(self.ctx, session, kinds, o, l) })?;
        if bytes.is_empty() { Ok(Vec::new()) } else { json("events_drain", &bytes) }
    }

    /// What the runtime can open: `systems`' answer.
    pub fn games(&self) -> Result<Vec<SystemRow>> {
        let f = entry!(self, games);
        json("games", &self.read(|o, l| unsafe { f(self.ctx, o, l) })?)
    }

    /// The game at `path` opened as a new session with the named session's options; its id.
    pub fn open_game(&self, session: SessionId, path: &str, engine: Option<&str>) -> Result<SessionId> {
        let f = entry!(self, open_game);
        let (e, el) = text(engine);
        self.status(unsafe { f(self.ctx, session, path.as_ptr(), path.len(), e, el) }).map(|n| n as SessionId)
    }

    /// A console started empty as a new session; its id.
    pub fn open_console(&self, session: SessionId, console: &str, engine: Option<&str>) -> Result<SessionId> {
        let f = entry!(self, open_console);
        let (e, el) = text(engine);
        self.status(unsafe { f(self.ctx, session, console.as_ptr(), console.len(), e, el) }).map(|n| n as SessionId)
    }

    /// True when the provider implements `debug_caps` (session service 1.5+).
    pub fn has_debug_caps(&self) -> bool {
        has_entry!(self, debug_caps)
    }

    /// Architecture and dynamic debug capabilities as typed `DebugCaps`.
    pub fn debug_caps(&self, session: SessionId) -> Result<DebugCaps> {
        let f = entry!(self, debug_caps);
        json("debug_caps", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// Raw JSON returned by `debug_caps`.
    pub fn debug_caps_json(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, debug_caps);
        json("debug_caps", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// True when the provider implements `tilemap_layers` (session service 1.5+).
    pub fn has_tilemap_layers(&self) -> bool {
        has_entry!(self, tilemap_layers)
    }

    /// Bulk decoded tilemap layers as JSON array.
    pub fn tilemap_layers(&self, session: SessionId) -> Result<Value> {
        let f = entry!(self, tilemap_layers);
        json("tilemap_layers", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
    }

    /// True when the provider implements `gfx_view` (session service 1.5+).
    pub fn has_gfx_view(&self) -> bool {
        has_entry!(self, gfx_view)
    }

    /// Reads a hardware graphics image or pipeline command view by id; `None` when absent.
    pub fn gfx_view(&self, session: SessionId, view: &str) -> Result<Option<Vec<u8>>> {
        let f = entry!(self, gfx_view);
        self.read_absent(|o, l| unsafe { f(self.ctx, session, view.as_ptr(), view.len(), o, l) })
    }

    /// True when the provider implements `trace_op` (session service 1.7+).
    pub fn has_trace_op(&self) -> bool {
        has_entry!(self, trace_op)
    }

    /// Executes an `EMUSEN_SESSION_TRACE_*` operation (session service 1.7+).
    pub fn trace_op(&self, session: SessionId, op: u32, args: &Value) -> Result<Vec<u8>> {
        let f = entry!(self, trace_op);
        let bytes = to_json(args);
        self.read(|o, l| unsafe { f(self.ctx, session, op, bytes.as_ptr(), bytes.len(), o, l) })
    }

    /// Arms instruction tracing for `processors` with optional ring `capacity`, `condition`, memory and register capture.
    pub fn trace_arm(
        &self,
        session: SessionId,
        processors: &[u32],
        capacity: Option<u32>,
        condition: Option<&str>,
        memory: bool,
        registers: bool,
    ) -> Result<()> {
        let mut spec = serde_json::json!({
            "processors": processors,
            "memory": memory,
            "registers": registers,
        });
        if let Some(cap) = capacity {
            spec["capacity"] = serde_json::json!(cap);
        }
        if let Some(cond) = condition.filter(|c| !c.trim().is_empty()) {
            spec["condition"] = serde_json::json!(cond);
        }
        self.trace_op(session, raw::EMUSEN_SESSION_TRACE_ARM, &spec).map(drop)
    }

    /// Disarms instruction tracing.
    pub fn trace_disarm(&self, session: SessionId) -> Result<()> {
        self.trace_op(session, raw::EMUSEN_SESSION_TRACE_DISARM, &serde_json::json!({})).map(drop)
    }

    /// Clears buffered trace records.
    pub fn trace_clear(&self, session: SessionId) -> Result<()> {
        self.trace_op(session, raw::EMUSEN_SESSION_TRACE_CLEAR, &serde_json::json!({})).map(drop)
    }

    /// Reads instruction trace ring status as typed `TraceStatus`.
    pub fn trace_status(&self, session: SessionId) -> Result<TraceStatus> {
        json("trace_status", &self.trace_op(session, raw::EMUSEN_SESSION_TRACE_STATUS, &serde_json::json!({}))?)
    }

    /// Reads instruction trace ring status as raw JSON.
    pub fn trace_status_json(&self, session: SessionId) -> Result<Value> {
        json("trace_status", &self.trace_op(session, raw::EMUSEN_SESSION_TRACE_STATUS, &serde_json::json!({}))?)
    }

    /// Reads recent instruction trace rows as typed `TraceTail`.
    pub fn trace_tail(&self, session: SessionId, count: u32, offset: u32, processor: Option<u32>) -> Result<TraceTail> {
        let mut spec = serde_json::json!({ "count": count, "offset": offset });
        if let Some(p) = processor {
            spec["processor"] = serde_json::json!(p);
        }
        json("trace_tail", &self.trace_op(session, raw::EMUSEN_SESSION_TRACE_TAIL, &spec)?)
    }

    /// Reads recent instruction trace rows as raw JSON.
    pub fn trace_tail_json(&self, session: SessionId, count: u32, offset: u32, processor: Option<u32>) -> Result<Value> {
        let mut spec = serde_json::json!({ "count": count, "offset": offset });
        if let Some(p) = processor {
            spec["processor"] = serde_json::json!(p);
        }
        json("trace_tail", &self.trace_op(session, raw::EMUSEN_SESSION_TRACE_TAIL, &spec)?)
    }

    /// Exports buffered instruction trace rows to `path`; returns `{"path","written"}`.
    pub fn trace_export(&self, session: SessionId, path: &str, count: Option<u32>) -> Result<Value> {
        let mut spec = serde_json::json!({ "path": path });
        if let Some(n) = count {
            spec["count"] = serde_json::json!(n);
        }
        json("trace_export", &self.trace_op(session, raw::EMUSEN_SESSION_TRACE_EXPORT, &spec)?)
    }

    /// Starts or stops live instruction trace streaming to `path` (`None` stops streaming).
    pub fn trace_stream(&self, session: SessionId, path: Option<&str>) -> Result<()> {
        let spec = match path {
            Some(p) => serde_json::json!({ "path": p }),
            None => serde_json::json!({ "path": null }),
        };
        self.trace_op(session, raw::EMUSEN_SESSION_TRACE_STREAM, &spec).map(drop)
    }

    /// True when the provider implements `hw_events_op` (session service 1.7+).
    pub fn has_hw_events_op(&self) -> bool {
        has_entry!(self, hw_events_op)
    }

    /// Executes an `EMUSEN_SESSION_HW_EVENTS_*` operation (session service 1.7+).
    pub fn hw_events_op(&self, session: SessionId, op: u32, args: &Value) -> Result<Vec<u8>> {
        let f = entry!(self, hw_events_op);
        let bytes = to_json(args);
        self.read(|o, l| unsafe { f(self.ctx, session, op, bytes.as_ptr(), bytes.len(), o, l) })
    }

    /// Arms hardware event recording for `categories` bitmask (`EMUSEN_HW_EVENT_*`).
    pub fn hw_events_arm(&self, session: SessionId, categories: u32) -> Result<()> {
        self.hw_events_op(session, raw::EMUSEN_SESSION_HW_EVENTS_ARM, &serde_json::json!({ "categories": categories })).map(drop)
    }

    /// Disarms hardware event recording.
    pub fn hw_events_disarm(&self, session: SessionId) -> Result<()> {
        self.hw_events_op(session, raw::EMUSEN_SESSION_HW_EVENTS_DISARM, &serde_json::json!({})).map(drop)
    }

    /// Reads hardware event logger status and current beam position as typed `HwEventsStatus`.
    pub fn hw_events_status(&self, session: SessionId) -> Result<HwEventsStatus> {
        json("hw_events_status", &self.hw_events_op(session, raw::EMUSEN_SESSION_HW_EVENTS_STATUS, &serde_json::json!({}))?)
    }

    /// Reads hardware event logger status as raw JSON.
    pub fn hw_events_status_json(&self, session: SessionId) -> Result<Value> {
        json("hw_events_status", &self.hw_events_op(session, raw::EMUSEN_SESSION_HW_EVENTS_STATUS, &serde_json::json!({}))?)
    }

    /// Reads a frame snapshot of hardware events as typed `HwEventsSnapshot`.
    pub fn hw_events_snapshot(&self, session: SessionId, which: u32, categories: Option<u32>, limit: Option<u32>) -> Result<HwEventsSnapshot> {
        let mut spec = serde_json::json!({ "which": which });
        if let Some(c) = categories {
            spec["categories"] = serde_json::json!(c);
        }
        if let Some(lim) = limit {
            spec["limit"] = serde_json::json!(lim);
        }
        json("hw_events_snapshot", &self.hw_events_op(session, raw::EMUSEN_SESSION_HW_EVENTS_SNAPSHOT, &spec)?)
    }

    /// Reads a frame snapshot of hardware events as raw JSON.
    pub fn hw_events_snapshot_json(&self, session: SessionId, which: u32, categories: Option<u32>, limit: Option<u32>) -> Result<Value> {
        let mut spec = serde_json::json!({ "which": which });
        if let Some(c) = categories {
            spec["categories"] = serde_json::json!(c);
        }
        if let Some(lim) = limit {
            spec["limit"] = serde_json::json!(lim);
        }
        json("hw_events_snapshot", &self.hw_events_op(session, raw::EMUSEN_SESSION_HW_EVENTS_SNAPSHOT, &spec)?)
    }

    /// Renders a raster hardware-event canvas as packed `[u32_le w][u32_le h][RGBA8888]`.
    pub fn hw_events_canvas(&self, session: SessionId, which: u32, categories: Option<u32>, backdrop: bool) -> Result<Vec<u8>> {
        let mut spec = serde_json::json!({ "which": which, "backdrop": backdrop });
        if let Some(c) = categories {
            spec["categories"] = serde_json::json!(c);
        }
        self.hw_events_op(session, raw::EMUSEN_SESSION_HW_EVENTS_CANVAS, &spec)
    }

    /// True when the provider implements `cdl_op` (session service 1.7+).
    pub fn has_cdl_op(&self) -> bool {
        has_entry!(self, cdl_op)
    }

    /// Executes an `EMUSEN_SESSION_CDL_*` operation (session service 1.7+).
    pub fn cdl_op(&self, session: SessionId, op: u32, args: &Value) -> Result<Vec<u8>> {
        let f = entry!(self, cdl_op);
        let bytes = to_json(args);
        self.read(|o, l| unsafe { f(self.ctx, session, op, bytes.as_ptr(), bytes.len(), o, l) })
    }

    /// Arms 8-bit Code/Data Logger tracking on `space`.
    pub fn cdl_arm(&self, session: SessionId, space: &str) -> Result<()> {
        self.cdl_op(session, raw::EMUSEN_SESSION_CDL_ARM, &serde_json::json!({ "space": space })).map(drop)
    }

    /// Disarms 8-bit Code/Data Logger tracking on `space`.
    pub fn cdl_disarm(&self, session: SessionId, space: &str) -> Result<()> {
        self.cdl_op(session, raw::EMUSEN_SESSION_CDL_DISARM, &serde_json::json!({ "space": space })).map(drop)
    }

    /// Clears the CDL bitmap for `space`.
    pub fn cdl_clear(&self, session: SessionId, space: &str) -> Result<()> {
        self.cdl_op(session, raw::EMUSEN_SESSION_CDL_CLEAR, &serde_json::json!({ "space": space })).map(drop)
    }

    /// Reads CDL classification summary as typed `CdlStatus`.
    pub fn cdl_status(&self, session: SessionId, space: Option<&str>) -> Result<CdlStatus> {
        let spec = match space {
            Some(sp) => serde_json::json!({ "space": sp }),
            None => serde_json::json!({}),
        };
        json("cdl_status", &self.cdl_op(session, raw::EMUSEN_SESSION_CDL_STATUS, &spec)?)
    }

    /// Reads CDL classification summary as raw JSON.
    pub fn cdl_status_json(&self, session: SessionId, space: Option<&str>) -> Result<Value> {
        let spec = match space {
            Some(sp) => serde_json::json!({ "space": sp }),
            None => serde_json::json!({}),
        };
        json("cdl_status", &self.cdl_op(session, raw::EMUSEN_SESSION_CDL_STATUS, &spec)?)
    }

    /// Reads raw 8-bit CDL classification flags over `[address, address + length)` in `space`.
    pub fn cdl_slice(&self, session: SessionId, space: &str, address: u32, length: u32) -> Result<Vec<u8>> {
        self.cdl_op(
            session,
            raw::EMUSEN_SESSION_CDL_SLICE,
            &serde_json::json!({ "space": space, "address": address, "length": length }),
        )
    }

    /// Exports `space`'s CDL bitmap to `path` (returning `{"path","bytes"}` JSON bytes) or raw bytes when `path` is `None`.
    pub fn cdl_export(&self, session: SessionId, space: &str, path: Option<&str>) -> Result<Vec<u8>> {
        let spec = match path {
            Some(p) => serde_json::json!({ "space": space, "path": p }),
            None => serde_json::json!({ "space": space }),
        };
        self.cdl_op(session, raw::EMUSEN_SESSION_CDL_EXPORT, &spec)
    }

    /// Imports a `.cdl` bitmap from `path` into `space` (overwriting or merging).
    pub fn cdl_import(&self, session: SessionId, space: &str, path: &str, merge: bool) -> Result<()> {
        self.cdl_op(
            session,
            raw::EMUSEN_SESSION_CDL_IMPORT,
            &serde_json::json!({ "space": space, "path": path, "merge": merge }),
        )
        .map(drop)
    }

    /// True when the provider implements `mmio_registers` (session service 1.7+).
    pub fn has_mmio_registers(&self) -> bool {
        has_entry!(self, mmio_registers)
    }

    /// Reads structured MMIO/unit register bitfield decode for the session's system as typed `MmioRegisters`.
    pub fn mmio_registers(&self, session: SessionId, group: Option<&str>) -> Result<MmioRegisters> {
        let f = entry!(self, mmio_registers);
        let (gp, gpl) = text(group);
        json("mmio_registers", &self.read(|o, l| unsafe { f(self.ctx, session, gp, gpl, o, l) })?)
    }

    /// Reads structured MMIO/unit register bitfield decode as raw JSON.
    pub fn mmio_registers_json(&self, session: SessionId, group: Option<&str>) -> Result<Value> {
        let f = entry!(self, mmio_registers);
        let (gp, gpl) = text(group);
        json("mmio_registers", &self.read(|o, l| unsafe { f(self.ctx, session, gp, gpl, o, l) })?)
    }

    /// True when the provider implements `space_search` (session service 1.7+).
    pub fn has_space_search(&self) -> bool {
        has_entry!(self, space_search)
    }

    /// Searches `space` by `kind` (`hex`, `u8`, `u16le`, `u16be`, `u32le`, `u32be`, `ascii`, `utf8`, `relative`) as typed `SpaceSearchResult`.
    pub fn space_search(
        &self,
        session: SessionId,
        space: &str,
        kind: &str,
        pattern: &str,
        start: Option<u32>,
        end: Option<u32>,
        limit: Option<u32>,
    ) -> Result<SpaceSearchResult> {
        let mut spec = serde_json::json!({ "space": space, "kind": kind, "pattern": pattern });
        if let Some(s) = start {
            spec["start"] = serde_json::json!(s);
        }
        if let Some(e) = end {
            spec["end"] = serde_json::json!(e);
        }
        if let Some(lim) = limit {
            spec["limit"] = serde_json::json!(lim);
        }
        let f = entry!(self, space_search);
        let bytes = to_json(&spec);
        json("space_search", &self.read(|o, l| unsafe { f(self.ctx, session, bytes.as_ptr(), bytes.len(), o, l) })?)
    }

    /// Searches a memory space using a raw JSON spec and returns raw JSON.
    pub fn space_search_json(&self, session: SessionId, spec: &Value) -> Result<Value> {
        let f = entry!(self, space_search);
        let bytes = to_json(spec);
        json("space_search", &self.read(|o, l| unsafe { f(self.ctx, session, bytes.as_ptr(), bytes.len(), o, l) })?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Wrap {
        table: NonNull<raw::emusen_session_v1>,
    }

    unsafe extern "C" fn stub_caps(_: *mut std::ffi::c_void, _: u32, _: *mut u8, _: usize) -> i64 {
        0
    }

    unsafe extern "C" fn stub_gfx(_: *mut std::ffi::c_void, _: u32, _: *const u8, _: usize, _: *mut u8, _: usize) -> i64 {
        0
    }

    unsafe extern "C" fn stub_op(_: *mut std::ffi::c_void, _: u32, _: u32, _: *const u8, _: usize, _: *mut u8, _: usize) -> i64 {
        0
    }

    #[test]
    fn v15_and_v17_tail_slots_respect_table_size_and_nullability() {
        let v14_size = std::mem::offset_of!(raw::emusen_session_v1, debug_caps);
        assert_eq!(v14_size % std::mem::size_of::<usize>(), 0);
        let mut truncated14 = vec![0usize; v14_size / std::mem::size_of::<usize>()];
        unsafe { std::ptr::write(truncated14.as_mut_ptr().cast::<u32>(), v14_size as u32) };
        let w14 = Wrap { table: NonNull::new(truncated14.as_mut_ptr().cast()).unwrap() };
        assert!(!has_entry!(w14, debug_caps));
        assert!(!has_entry!(w14, tilemap_layers));
        assert!(!has_entry!(w14, gfx_view));
        assert!(!has_entry!(w14, trace_op));
        assert!(!has_entry!(w14, hw_events_op));
        assert!(!has_entry!(w14, cdl_op));
        assert!(!has_entry!(w14, mmio_registers));
        assert!(!has_entry!(w14, space_search));

        let v16_size = std::mem::offset_of!(raw::emusen_session_v1, trace_op);
        assert_eq!(v16_size % std::mem::size_of::<usize>(), 0);
        let mut truncated16 = vec![0usize; v16_size / std::mem::size_of::<usize>()];
        unsafe { std::ptr::write(truncated16.as_mut_ptr().cast::<u32>(), v16_size as u32) };
        let w16 = Wrap { table: NonNull::new(truncated16.as_mut_ptr().cast()).unwrap() };
        assert!(!has_entry!(w16, trace_op));
        assert!(!has_entry!(w16, hw_events_op));
        assert!(!has_entry!(w16, cdl_op));
        assert!(!has_entry!(w16, mmio_registers));
        assert!(!has_entry!(w16, space_search));

        let full = raw::emusen_session_v1 {
            size: std::mem::size_of::<raw::emusen_session_v1>() as u32,
            debug_caps: Some(stub_caps),
            tilemap_layers: Some(stub_caps),
            gfx_view: Some(stub_gfx),
            trace_op: Some(stub_op),
            hw_events_op: Some(stub_op),
            cdl_op: Some(stub_op),
            mmio_registers: Some(stub_gfx),
            space_search: Some(stub_gfx),
            ..unsafe { std::mem::zeroed() }
        };
        let w17 = Wrap { table: NonNull::from(&full) };
        assert!(has_entry!(w17, debug_caps));
        assert!(has_entry!(w17, trace_op));
        assert!(has_entry!(w17, hw_events_op));
        assert!(has_entry!(w17, cdl_op));
        assert!(has_entry!(w17, mmio_registers));
        assert!(has_entry!(w17, space_search));
        let full_null = raw::emusen_session_v1 { space_search: None, ..full };
        let w17_null = Wrap { table: NonNull::from(&full_null) };
        assert!(!has_entry!(w17_null, space_search));
    }
}
