//! Memory hex, CDL/heatmap overlay, CPU disassembly, trace logger, and profiler snapshot collectors.

use super::formatters::{
    format_bp_entries, format_disasm_entries, format_freeze_entries, format_hex_rows_annotated, format_label_entries,
    format_profile_entries, format_register_entries, format_stack_entries, format_trace_entries, format_watch_entries,
};
use super::probes::probe_memory_at;
use super::{space_named, DebugSource, HexRow, WorkbenchState, MEMORY_PAGE_BYTES, MEM_SEARCH_KINDS};
use serde_json::{json, Value};

pub(super) struct MemoryCollected {
    pub side_effects: bool,
    pub mem_buf: Vec<u8>,
    pub mem_rows: Vec<HexRow>,
    pub mem_search_doc: Value,
    pub mem_overlays_doc: Value,
    pub memory_cursor: Value,
}

pub(super) struct CpuTraceCollected<'a> {
    pub pc: Option<u32>,
    pub code_space: Option<&'a str>,
    pub writable_registers: bool,
    pub disasm_hints: Vec<String>,
    pub disasm_hint_label: String,
    pub cdl_doc: Value,
    pub breakpoints: Value,
    pub registers: Vec<Value>,
    pub disasm: Vec<Value>,
    pub call_stack: Vec<Value>,
    pub trace_doc: Value,
    pub watches: Vec<Value>,
    pub freezes: Vec<Value>,
    pub labels_list: Vec<Value>,
    pub coverage_doc: Value,
    pub profile_doc: Value,
}

pub(super) fn collect_memory_cdl(
    src: &dyn DebugSource,
    state: &mut WorkbenchState,
    spaces: &[Value],
    need_mem: bool,
    can_cdl: bool,
) -> MemoryCollected {
    if state.selected_space.is_empty()
        || !spaces.iter().any(|s| s.get("name").and_then(Value::as_str) == Some(state.selected_space.as_str()))
    {
        state.selected_space = spaces
            .iter()
            .find(|s| !s.get("side_effects").and_then(Value::as_bool).unwrap_or(false))
            .or_else(|| spaces.first())
            .and_then(|s| s.get("name").and_then(Value::as_str))
            .unwrap_or("")
            .to_owned();
    }
    let selected_space_info = spaces.iter().find(|s| s.get("name").and_then(Value::as_str) == Some(state.selected_space.as_str()));
    let side_effects = selected_space_info.and_then(|s| s.get("side_effects").and_then(Value::as_bool)).unwrap_or(false);
    let space_size = selected_space_info.and_then(|s| s.get("size").and_then(Value::as_u64)).unwrap_or(0);
    let mut mem_buf = vec![0u8; MEMORY_PAGE_BYTES];
    let mem_rows = if need_mem && !state.selected_space.is_empty() && !side_effects {
        let max_read = if space_size > 0 && u64::from(state.memory_addr) < space_size {
            ((space_size - u64::from(state.memory_addr)) as usize).min(MEMORY_PAGE_BYTES)
        } else if space_size == 0 {
            MEMORY_PAGE_BYTES
        } else {
            0
        };
        if max_read > 0 && src.space_read(&state.selected_space, state.memory_addr, &mut mem_buf[..max_read]).is_ok() {
            let heatmap_slice = if state.mem_heatmap_enabled {
                src.counters_slice(state.memory_addr, max_read as u32).ok().flatten().filter(|cs| {
                    cs.get("space")
                        .and_then(Value::as_str)
                        .filter(|s| !s.is_empty())
                        .is_none_or(|s| s.eq_ignore_ascii_case(&state.selected_space))
                })
            } else {
                None
            };
            let mem_cdl = if state.mem_cdl_overlay_enabled && can_cdl {
                src.cdl_slice(&state.selected_space, state.memory_addr, max_read as u32).ok().flatten()
            } else {
                None
            };
            format_hex_rows_annotated(state.memory_addr, &mem_buf, max_read, heatmap_slice.as_ref(), mem_cdl.as_deref())
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    let mem_search_kind_label = MEM_SEARCH_KINDS
        .iter()
        .find(|(k, _)| *k == state.mem_search_kind)
        .map_or("HEX", |(_, l)| *l);
    let mem_search_status = if state.mem_search_pattern.is_empty() {
        String::new()
    } else if state.mem_search_truncated {
        format!("{} hits (showing {})", state.mem_search_total, state.mem_search_matches.len())
    } else {
        format!("{} hits", state.mem_search_total)
    };
    let mem_search_doc = json!({
        "kind": state.mem_search_kind,
        "kindLabel": mem_search_kind_label,
        "pattern": state.mem_search_pattern,
        "total": state.mem_search_total,
        "truncated": state.mem_search_truncated,
        "statusText": mem_search_status,
        "cursor": state.mem_search_cursor,
        "matches": state.mem_search_matches,
    });
    let mem_overlays_doc = json!({
        "heatmap": state.mem_heatmap_enabled,
        "cdl": state.mem_cdl_overlay_enabled,
        "canCdl": can_cdl,
    });

    let cursor_idx = state.memory_cursor.min(MEMORY_PAGE_BYTES.saturating_sub(1));
    let cursor_addr = state.memory_addr.wrapping_add(cursor_idx as u32);
    let b0 = mem_buf.get(cursor_idx).copied().unwrap_or(0);
    let b1 = mem_buf.get(cursor_idx + 1).copied().unwrap_or(0);
    let b2 = mem_buf.get(cursor_idx + 2).copied().unwrap_or(0);
    let b3 = mem_buf.get(cursor_idx + 3).copied().unwrap_or(0);
    let memory_cursor = json!({
        "offset": cursor_idx,
        "addr": cursor_addr,
        "addrHex": format!("{cursor_addr:06X}"),
        "u8": format!("0x{b0:02X} ({b0} / {})", b0 as i8),
        "u16le": format!("0x{:04X}", u16::from_le_bytes([b0, b1])),
        "u16be": format!("0x{:04X}", u16::from_be_bytes([b0, b1])),
        "u32le": format!("0x{:08X}", u32::from_le_bytes([b0, b1, b2, b3])),
        "u32be": format!("0x{:08X}", u32::from_be_bytes([b0, b1, b2, b3])),
    });
    if state.active_tab == "memory" && !mem_rows.is_empty() && state.probe.as_ref().is_none_or(|p| p.kind == "memory") {
        probe_memory_at(Some(src), state, &mem_buf, cursor_idx);
    }

    MemoryCollected { side_effects, mem_buf, mem_rows, mem_search_doc, mem_overlays_doc, memory_cursor }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn collect_cpu_trace<'a>(
    src: &dyn DebugSource,
    state: &mut WorkbenchState,
    spaces: &[Value],
    processors: &'a [Value],
    debug_caps: Option<&Value>,
    active_tool: &str,
    need_cpu: bool,
    can_cdl: bool,
    can_trace: bool,
) -> CpuTraceCollected<'a> {
    let active_cpu_obj = processors.iter().find(|p| p.get("index").and_then(Value::as_u64) == Some(u64::from(state.selected_cpu)));
    let pc = active_cpu_obj.and_then(|p| p.get("pc").and_then(Value::as_u64)).map(|v| v as u32);
    let code_space = active_cpu_obj.and_then(|p| p.get("code_space").and_then(Value::as_str));
    let writable_registers = active_cpu_obj
        .and_then(|p| p.get("writable_registers").and_then(Value::as_bool))
        .unwrap_or(false);
    let disasm_hints: Vec<String> = debug_caps
        .and_then(|dc| dc.get("disasm_hints").and_then(Value::as_array))
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect::<Vec<_>>())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| vec!["auto".to_owned()]);
    if !disasm_hints.iter().any(|h| h.eq_ignore_ascii_case(&state.disasm_hint)) {
        state.disasm_hint = disasm_hints[0].clone();
    }
    let disasm_hint_label = format!("Mode: {}", state.disasm_hint.to_ascii_uppercase());

    // CDL status and code-space gutter slice.
    let default_cdl_space = code_space
        .or_else(|| space_named(spaces, &["ROM", "PRG", "RAM", "WRAM", "CpuBus"]))
        .unwrap_or("")
        .to_owned();
    if state.cdl_space.is_empty() || space_named(spaces, &[&state.cdl_space]).is_none() {
        state.cdl_space = default_cdl_space;
    }
    let cdl_raw = if (need_cpu || state.active_tab == "memory") && can_cdl {
        src.cdl_status(None).ok().flatten()
    } else {
        None
    };
    let cdl_doc = if let Some(ref raw_cdl) = cdl_raw {
        let sp_list = raw_cdl.get("spaces").and_then(Value::as_array).cloned().unwrap_or_default();
        let active_sp = sp_list
            .iter()
            .find(|s| s.get("space").and_then(Value::as_str).is_some_and(|n| n.eq_ignore_ascii_case(&state.cdl_space)))
            .or_else(|| sp_list.first());
        if let Some(a) = active_sp {
            let sp_name = a.get("space").and_then(Value::as_str).unwrap_or(&state.cdl_space).to_owned();
            let sz = a.get("size").and_then(Value::as_u64).unwrap_or(0);
            let armed = a.get("armed").and_then(Value::as_bool).unwrap_or(false);
            let code_b = a.get("code_bytes").and_then(Value::as_u64).unwrap_or(0);
            let data_b = a.get("data_bytes").and_then(Value::as_u64).unwrap_or(0);
            let drawn_b = a.get("drawn_bytes").and_then(Value::as_u64).unwrap_or(0);
            let unreached_b = a.get("unreached_bytes").and_then(Value::as_u64).unwrap_or(0);
            let subs = a.get("sub_entries").and_then(Value::as_u64).unwrap_or(0);
            let reached = sz.saturating_sub(unreached_b);
            let pct = if sz > 0 { (reached as f64 / sz as f64) * 100.0 } else { 0.0 };
            let cov_text = format!("CDL {sp_name}: {pct:.1}% · C:{code_b} D:{data_b} G:{drawn_b} SUB:{subs}");
            json!({
                "supported": raw_cdl.get("supported").and_then(Value::as_bool).unwrap_or(true),
                "armed": armed,
                "space": sp_name,
                "size": sz,
                "codeBytes": code_b,
                "dataBytes": data_b,
                "drawnBytes": drawn_b,
                "unreachedBytes": unreached_b,
                "subEntries": subs,
                "percent": pct,
                "coverageText": cov_text,
                "spaces": sp_list,
            })
        } else {
            json!({ "supported": can_cdl, "armed": false, "space": state.cdl_space, "coverageText": format!("CDL {}", state.cdl_space), "spaces": [] })
        }
    } else {
        json!({ "supported": can_cdl, "armed": false, "space": state.cdl_space, "coverageText": "", "spaces": [] })
    };

    let mut breakpoints = if !processors.is_empty() && (need_cpu || state.active_tab == "breakpoints") {
        src.bp_list(state.selected_cpu).unwrap_or_else(|_| json!({ "code": [], "data": [] }))
    } else {
        json!({ "code": [], "data": [] })
    };
    let mut bp_code_addrs = Vec::new();
    let mut bp_all = Vec::new();
    if let Some(obj) = breakpoints.as_object_mut() {
        let code_bps = format_bp_entries(obj.get("code").and_then(Value::as_array).cloned().unwrap_or_default(), false);
        for bp in &code_bps {
            if let Some(a) = bp.get("address").and_then(Value::as_u64) {
                bp_code_addrs.push(a);
            }
        }
        let data_bps = format_bp_entries(obj.get("data").and_then(Value::as_array).cloned().unwrap_or_default(), true);
        bp_all.extend(code_bps.iter().cloned());
        bp_all.extend(data_bps.iter().cloned());
        obj.insert("code".into(), Value::Array(code_bps));
        obj.insert("data".into(), Value::Array(data_bps));
        obj.insert("all".into(), Value::Array(bp_all));
    }
    let registers = if need_cpu && !processors.is_empty() {
        format_register_entries(src.registers(state.selected_cpu).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default())
    } else {
        Vec::new()
    };
    if !registers.is_empty() {
        state.reg_cursor = state.reg_cursor.min(registers.len() - 1);
    } else {
        state.reg_cursor = 0;
    }
    let disasm_start = state.disasm_addr.or(pc).unwrap_or(0);
    let disasm = if need_cpu && !processors.is_empty() {
        let hint_vec = if state.disasm_hint.eq_ignore_ascii_case("auto") { Vec::new() } else { vec![state.disasm_hint.clone()] };
        let raw_dis = src
            .disassemble_ex(state.selected_cpu, code_space, disasm_start, 32, &hint_vec)
            .or_else(|_| src.disassemble(state.selected_cpu, code_space, disasm_start, 32))
            .ok()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        let dis_cdl = if can_cdl && !state.cdl_space.is_empty() && !raw_dis.is_empty() {
            let min_a = raw_dis.first().and_then(|r| r.get("address").and_then(Value::as_u64)).unwrap_or(u64::from(disasm_start)) as u32;
            let max_a = raw_dis.last().and_then(|r| r.get("address").and_then(Value::as_u64)).unwrap_or(u64::from(min_a)) as u32;
            let span = max_a.saturating_sub(min_a).saturating_add(16).min(1024);
            src.cdl_slice(&state.cdl_space, min_a, span).ok().flatten().map(|b| (min_a, b))
        } else {
            None
        };
        let (c_base, c_slice) = match dis_cdl.as_ref() {
            Some((b, v)) => (*b, Some(v.as_slice())),
            None => (0, None),
        };
        format_disasm_entries(raw_dis, pc, &bp_code_addrs, c_base, c_slice)
    } else {
        Vec::new()
    };
    let call_stack = if need_cpu && !processors.is_empty() {
        format_stack_entries(src.call_stack(state.selected_cpu, 16).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default())
    } else {
        Vec::new()
    };

    // Trace Logger status and rows (CPU / Trace sub-tab).
    let trace_doc = if state.active_tab == "trace" {
        let st = src.trace_status().ok().flatten();
        let supported = st.as_ref().and_then(|v| v.get("supported").and_then(Value::as_bool)).unwrap_or(can_trace);
        let armed = st.as_ref().and_then(|v| v.get("armed").and_then(Value::as_bool)).unwrap_or(false);
        let buffered = st.as_ref().and_then(|v| v.get("buffered").and_then(Value::as_u64)).unwrap_or(0);
        let total_rec = st.as_ref().and_then(|v| v.get("total_recorded").and_then(Value::as_u64)).unwrap_or(0);
        let stream_path = st.as_ref().and_then(|v| v.get("streaming_path").and_then(Value::as_str)).unwrap_or("").to_owned();
        let cond = st
            .as_ref()
            .and_then(|v| v.get("condition").and_then(Value::as_str))
            .map(str::to_owned)
            .unwrap_or_else(|| state.trace_condition.clone());
        let rows = if supported {
            src.trace_tail(200, 0, None)
                .ok()
                .flatten()
                .and_then(|v| v.get("rows").and_then(Value::as_array).cloned())
                .map(format_trace_entries)
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        if !rows.is_empty() {
            state.trace_cursor = state.trace_cursor.min(rows.len() - 1);
        } else {
            state.trace_cursor = 0;
        }
        let cond_label = if cond.is_empty() { "Filter: None".to_owned() } else { format!("Filter: {cond}") };
        let status_text = format!(
            "{} · {} buffered ({} total){}",
            if armed { "ARMED" } else { "IDLE" },
            buffered,
            total_rec,
            if stream_path.is_empty() { String::new() } else { " · STREAMING".to_owned() }
        );
        json!({
            "supported": supported,
            "armed": armed,
            "buffered": buffered,
            "total": total_rec,
            "condition": cond,
            "conditionLabel": cond_label,
            "streaming": !stream_path.is_empty(),
            "streamingPath": stream_path,
            "statusText": status_text,
            "cursor": state.trace_cursor,
            "rows": rows,
        })
    } else {
        json!({ "supported": can_trace, "armed": false, "buffered": 0, "total": 0, "condition": state.trace_condition, "conditionLabel": "", "streaming": false, "statusText": "", "cursor": 0, "rows": [] })
    };
    let watches = format_watch_entries(src.watch_list().ok().and_then(|v| v.as_array().cloned()).unwrap_or_default());
    let freezes = if active_tool == "memory" {
        format_freeze_entries(src.freezes().ok().and_then(|v| v.as_array().cloned()).unwrap_or_default())
    } else {
        Vec::new()
    };
    let labels_list = if active_tool == "memory" || active_tool == "cpu" {
        format_label_entries(src.labels().ok().and_then(|v| v.as_array().cloned()).unwrap_or_default())
    } else {
        Vec::new()
    };

    // Coverage and Profiler status (CPU / Profile).
    let coverage_doc = if active_tool == "cpu" && !processors.is_empty() {
        match src.coverage_status(state.selected_cpu).ok().flatten() {
            Some(v) => {
                let armed = v.get("armed").and_then(Value::as_bool).unwrap_or(false);
                let covered = v.get("covered").or_else(|| v.get("unique")).and_then(Value::as_u64).unwrap_or(0);
                let total = v.get("total").or_else(|| v.get("instructions")).and_then(Value::as_u64).unwrap_or(0);
                let pct = v.get("percent").and_then(Value::as_f64).unwrap_or_else(|| {
                    if total > 0 { (covered as f64 / total as f64) * 100.0 } else { 0.0 }
                });
                json!({
                    "available": true,
                    "armed": armed,
                    "covered": covered,
                    "total": total,
                    "percent": pct,
                    "percentText": format!("{pct:.1}% ({covered} PCs)"),
                })
            }
            None => json!({ "available": false, "armed": false, "percentText": "" }),
        }
    } else {
        json!({ "available": false, "armed": false, "percentText": "" })
    };
    let profile_doc = if state.active_tab == "profile" && !processors.is_empty() {
        let st_opt = src.profile_status(state.selected_cpu).ok().flatten();
        let hot = src.profile_hottest(state.selected_cpu, 32).ok().flatten().and_then(|v| v.as_array().cloned()).unwrap_or_default();
        json!({
            "available": st_opt.is_some(),
            "profiling": st_opt.as_ref().and_then(|v| v.get("profiling").and_then(Value::as_bool)).unwrap_or(false),
            "instructions": st_opt.as_ref().and_then(|v| v.get("instructions").and_then(Value::as_i64)).unwrap_or(0),
            "depth": st_opt.as_ref().and_then(|v| v.get("depth").and_then(Value::as_i64)).unwrap_or(0),
            "entries": format_profile_entries(hot),
        })
    } else {
        json!({ "available": false, "profiling": false, "entries": [] })
    };

    CpuTraceCollected {
        pc,
        code_space,
        writable_registers,
        disasm_hints,
        disasm_hint_label,
        cdl_doc,
        breakpoints,
        registers,
        disasm,
        call_stack,
        trace_doc,
        watches,
        freezes,
        labels_list,
        coverage_doc,
        profile_doc,
    }
}
