//! CPU, memory space, disassembly, breakpoint, watch, framelog, freeze, label, symbol, and search calls on `SessionService`.

use super::SessionService;
use crate::error::Result;
use crate::out::{json, string, text, to_json};
use crate::raw;
use crate::shapes::{SessionId, SpaceInfo, SpaceSearchResult};
use serde_json::Value;

impl SessionService {
    /// Memory spaces exposed by the active session.
    pub fn spaces(&self, session: SessionId) -> Result<Vec<SpaceInfo>> {
        let f = entry!(self, spaces);
        json("spaces", &self.read(|o, l| unsafe { f(self.ctx, session, o, l) })?)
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
