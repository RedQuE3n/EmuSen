//! Coverage, profiler, access counters, instruction tracing, hardware events, and CDL operations on `SessionService`.

use super::SessionService;
use crate::error::Result;
use crate::out::{json, to_json};
use crate::raw;
use crate::shapes::{CdlStatus, CountersSlice, HwEventsSnapshot, HwEventsStatus, SessionId, TraceStatus, TraceTail};
use serde_json::Value;

impl SessionService {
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
}
