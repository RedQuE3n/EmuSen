//! Galaxia Stack Health and Flight Recorder snapshot formatting and row probes.

use super::{ObjectProbe, WorkbenchState};
use serde_json::{json, Value};

fn format_duration_ms(ms: u64) -> String {
    if ms < 1_000 {
        format!("{ms} ms")
    } else if ms < 60_000 {
        format!("{:.1} s", ms as f64 / 1_000.0)
    } else {
        let secs = ms / 1_000;
        format!("{:02}m {:02}s", secs / 60, secs % 60)
    }
}

pub(super) fn format_delta_us(us: u64) -> String {
    if us < 1_000 {
        format!("+{us}us")
    } else if us < 100_000 {
        format!("+{:.2}ms", us as f64 / 1_000.0)
    } else if us < 1_000_000 {
        format!("+{:.1}ms", us as f64 / 1_000.0)
    } else {
        format!("+{:.2}s", us as f64 / 1_000_000.0)
    }
}

fn screen_name_from_id(id: u32) -> &'static str {
    match id {
        0 => "Home",
        1 => "Consoles",
        2 => "Grid",
        3 => "Game",
        4 => "Pause",
        5 => "HomeCard",
        6 => "List",
        7 => "Search",
        8 => "SearchGrid",
        9 => "Esde",
        10 => "Themes",
        11 => "Settings",
        12 => "Cores",
        13 => "Tool",
        14 => "Page",
        15 => "Collections",
        16 => "Tools",
        17 => "Debug",
        _ => "Screen",
    }
}

/// Formats a Platform ABI v53 diagnostics snapshot into zero-logic QML summary, thread, and flight-recorder models.
pub fn format_stack_health(
    raw: Option<&Value>,
    last_dump: &str,
    pane: u8,
    thread_cursor: usize,
    event_cursor: usize,
) -> (Value, Vec<Value>, Vec<Value>) {
    let Some(snap) = raw else {
        let dump_banner = if last_dump.is_empty() { String::new() } else { format!("Last dump: {last_dump}") };
        return (
            json!({
                "available": false,
                "health": "OFFLINE",
                "isStall": false,
                "isWait": true,
                "isOk": false,
                "summaryLine": "Platform diagnostics not initialized",
                "stallDetail": "",
                "dumpPath": last_dump,
                "dumpBanner": dump_banner,
                "threadsTitle": "Named OS Threads (0)",
                "eventsTitle": "Flight Recorder Ring (0 / 512)",
                "pane": pane,
                "threadCursor": 0,
                "eventCursor": 0,
                "crystalGate": { "ownerText": "OFFLINE", "line1": "No snapshot", "line2": "" },
                "pictureFeed": { "builderPhase": "IDLE", "line1": "0 swaps", "line2": "" },
                "audioUi": { "screenText": "Debug", "line1": "--", "line2": "" },
            }),
            Vec::new(),
            Vec::new(),
        );
    };

    let pid = snap["pid"].as_u64().unwrap_or(0);
    let uptime_ms = snap["uptime_ms"].as_u64().unwrap_or(0);
    let wd_age = snap["watchdog_age_ms"].as_u64().map(format_duration_ms).unwrap_or_else(|| "idle".to_owned());
    let stall_seq = snap["stall_seq"].as_u64().unwrap_or(0);
    let stalls = snap["stalls"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let raw_health = snap["health"].as_str().unwrap_or("HEALTHY");

    let mut stalled_tids = std::collections::HashSet::new();
    let mut stall_parts = Vec::new();
    for s in stalls {
        if let Some(tid) = s["os_tid"].as_u64() {
            stalled_tids.insert(tid);
        }
        let kind = s["kind"].as_str().unwrap_or("stall");
        let tname = s["thread_name"].as_str().unwrap_or("?");
        let phase = s["phase"].as_str().unwrap_or("?");
        let dur = format_duration_ms(s["duration_ms"].as_u64().unwrap_or(0));
        stall_parts.push(format!("{kind}: {tname} in {phase} ({dur})"));
    }

    let raw_threads = snap["threads"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let clamped_thread_cursor = if raw_threads.is_empty() { 0 } else { thread_cursor.min(raw_threads.len() - 1) };
    let mut any_wait = false;
    let mut any_stall = !stalls.is_empty() || raw_health.eq_ignore_ascii_case("STALLED");
    let mut threads_rows = Vec::with_capacity(raw_threads.len());
    for (idx, t) in raw_threads.iter().enumerate() {
        let tid = t["os_tid"].as_u64().unwrap_or(0);
        let name = t["name"].as_str().unwrap_or("unnamed");
        let role = t["role"].as_str().unwrap_or("Unknown");
        let phase = t["phase"].as_str().unwrap_or("Idle");
        let in_phase_ms = t["in_phase_ms"].as_u64();
        let os_state = t["os_state"].as_str().unwrap_or("-");
        let wchan = t["wchan"].as_str().unwrap_or("-");
        let transitions = t["transitions"].as_u64().unwrap_or(0);

        let watched_phase = matches!(phase, "ClosingJoin" | "InPictureWithdraw" | "WaitingCrystalGate");
        let wait_phase = watched_phase || matches!(phase, "WaitingSwap" | "WaitingDeviceTaken" | "ShaderCompile" | "SqlBusyWait");
        let is_stall = stalled_tids.contains(&tid) || (watched_phase && in_phase_ms.unwrap_or(0) >= 2_000);
        let is_wait = !is_stall && wait_phase && in_phase_ms.unwrap_or(0) >= 100;
        if is_stall {
            any_stall = true;
        } else if is_wait {
            any_wait = true;
        }
        let badge = if is_stall { "STALL" } else if is_wait { "WAIT" } else { "OK" };
        let age_text = in_phase_ms.map(format_duration_ms).unwrap_or_else(|| "-".to_owned());
        threads_rows.push(json!({
            "key": format!("thr-{tid}-{idx}"),
            "index": idx,
            "tid": tid,
            "tidText": format!("#{tid}"),
            "name": name,
            "role": role,
            "phase": phase,
            "badge": badge,
            "isStall": is_stall,
            "isWait": is_wait,
            "ageText": age_text,
            "osState": os_state,
            "wchan": wchan,
            "osWchanText": format!("{os_state} · {wchan}"),
            "transitionsText": format!("{transitions} tr"),
            "selected": pane == 0 && idx == clamped_thread_cursor,
        }));
    }

    let raw_events = snap["events"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let total_events = raw_events.len();
    let newest_first: Vec<&Value> = raw_events.iter().rev().take(128).collect();
    let clamped_event_cursor = if newest_first.is_empty() { 0 } else { event_cursor.min(newest_first.len() - 1) };
    let mut events_rows = Vec::with_capacity(newest_first.len());
    for (idx, ev) in newest_first.iter().enumerate() {
        let seq = ev["seq"].as_u64().unwrap_or(0);
        let delta_us = ev["delta_us"].as_u64().unwrap_or(0);
        let tid = ev["os_tid"].as_u64().unwrap_or(0);
        let sub = ev["subsystem"].as_str().unwrap_or("general");
        let level = ev["level"].as_str().unwrap_or("INFO");
        let kind = ev["kind"].as_str().unwrap_or("generic");
        let msg = ev["msg"].as_str().unwrap_or("");
        let arg_a = ev["arg_a"].as_u64().unwrap_or(0);
        let arg_b = ev["arg_b"].as_u64().unwrap_or(0);
        let is_error = matches!(level, "ERROR" | "FATAL");
        let is_warn = level == "WARN";
        let display_msg = if msg.is_empty() { format!("{kind} ({arg_a}, {arg_b})") } else { msg.to_owned() };
        events_rows.push(json!({
            "key": format!("ev-{seq}-{idx}"),
            "index": idx,
            "seq": seq,
            "seqText": format!("#{seq}"),
            "deltaText": format_delta_us(delta_us),
            "tid": tid,
            "tidText": format!("#{tid}"),
            "sub": sub,
            "level": level,
            "kind": kind,
            "msg": display_msg,
            "argA": arg_a,
            "argB": arg_b,
            "isError": is_error,
            "isWarn": is_warn,
            "selected": pane == 1 && idx == clamped_event_cursor,
        }));
    }

    let health = if any_stall { "STALLED" } else if any_wait { "WAIT" } else { "HEALTHY" };
    let is_stall = any_stall;
    let is_wait = !any_stall && any_wait;
    let is_ok = !is_stall && !is_wait;

    let gate = &snap["crystal_gate"];
    let gate_sid = gate["session_id"].as_u64().unwrap_or(0);
    let gate_owner = gate["owner_name"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| {
            let tid = gate["owner_tid"].as_u64().unwrap_or(0);
            (tid != 0).then(|| format!("tid #{tid}"))
        })
        .unwrap_or_else(|| "FREE".to_owned());
    let gate_frames = gate["total_frames"].as_u64().unwrap_or(0);
    let gate_age = gate["frame_age_ms"].as_u64().map(format_duration_ms).unwrap_or_else(|| "-".to_owned());
    let gate_pending = gate["pending_waiters"].as_u64().unwrap_or(0);
    let gate_max_wait = gate["max_gate_wait_ms"].as_f64().unwrap_or(0.0);
    let gate_line1 = if gate_sid == 0 {
        format!("Idle · {gate_frames} frames")
    } else {
        format!("Session #{gate_sid} · {gate_frames} frames")
    };
    let gate_line2 = format!("Age {gate_age} · {gate_pending} wait · Max {gate_max_wait:.2}ms");

    let feed = &snap["picture_feed"];
    let swaps = feed["swaps"].as_u64().unwrap_or(0);
    let handed = feed["handed"].as_u64().unwrap_or(0);
    let shown = feed["shown"].as_u64().unwrap_or(0);
    let dropped = feed["dropped"].as_u64().unwrap_or(0);
    let repeated = feed["repeated"].as_u64().unwrap_or(0);
    let builder_phase = feed["builder_phase"].as_str().unwrap_or("IDLE");
    let draw_owner = feed["drawing_name"]
        .as_str()
        .map(str::to_owned)
        .or_else(|| {
            let tid = feed["drawing_tid"].as_u64().unwrap_or(0);
            (tid != 0).then(|| format!("tid #{tid}"))
        })
        .unwrap_or_else(|| "idle".to_owned());
    let feed_line1 = format!("{swaps} swaps · Shown {shown}/{handed}");
    let feed_line2 = format!("{dropped} drop · {repeated} rep · Draw {draw_owner}");

    let audio = &snap["audio"];
    let sr = audio["sample_rate"].as_u64().unwrap_or(0);
    let dev_open = audio["device_open"].as_bool().unwrap_or(false);
    let queued = audio["queued_frames"].as_u64().unwrap_or(0);
    let target = audio["target_frames"].as_u64().unwrap_or(0);
    let ui = &snap["ui"];
    let shown_scr = screen_name_from_id(ui["shown_screen"].as_u64().unwrap_or(0) as u32);
    let prev_scr = screen_name_from_id(ui["prev_screen"].as_u64().unwrap_or(0) as u32);
    let wflags: Vec<&str> = ui["window_flag_names"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let audio_line1 = if sr > 0 {
        format!("{sr} Hz ({}) · {queued}/{target} fr", if dev_open { "OPEN" } else { "CLOSED" })
    } else {
        format!("Audio idle · {queued}/{target} fr")
    };
    let audio_line2 = if wflags.is_empty() { format!("Prev: {prev_scr}") } else { wflags.join(" · ") };

    let effective_dump = if !last_dump.is_empty() {
        last_dump.to_owned()
    } else {
        snap["last_dump_path"].as_str().unwrap_or("").to_owned()
    };
    let dump_banner = if effective_dump.is_empty() { String::new() } else { format!("Last dump: {effective_dump}") };
    let summary_line = format!("PID {pid} · Uptime {} · Watchdog {wd_age} · Stalls {stall_seq}", format_duration_ms(uptime_ms));
    let threads_title = format!("Named OS Threads ({})", threads_rows.len());
    let events_title = format!("Flight Recorder Ring ({total_events} / 512)");

    let health_doc = json!({
        "available": true,
        "health": health,
        "isStall": is_stall,
        "isWait": is_wait,
        "isOk": is_ok,
        "summaryLine": summary_line,
        "stallDetail": stall_parts.join(" | "),
        "dumpPath": effective_dump,
        "dumpBanner": dump_banner,
        "threadsTitle": threads_title,
        "eventsTitle": events_title,
        "pane": pane,
        "threadCursor": clamped_thread_cursor,
        "eventCursor": clamped_event_cursor,
        "crystalGate": {
            "ownerText": gate_owner,
            "line1": gate_line1,
            "line2": gate_line2,
        },
        "pictureFeed": {
            "builderPhase": builder_phase,
            "line1": feed_line1,
            "line2": feed_line2,
        },
        "audioUi": {
            "screenText": shown_scr,
            "line1": audio_line1,
            "line2": audio_line2,
        },
    });
    (health_doc, threads_rows, events_rows)
}

/// Populates `stackHealth`, `stackThreads`, and `stackEvents`, clamping cursors and updating the stack inspector probe.
pub(super) fn insert_stack_health(doc: &mut serde_json::Map<String, Value>, state: &mut WorkbenchState) {
    let raw_diag = if state.active_tab == "stack" { emusen_platform_client::diag::snapshot(0).ok().flatten() } else { None };
    insert_stack_health_from(doc, state, raw_diag.as_ref());
}

pub(super) fn insert_stack_health_from(doc: &mut serde_json::Map<String, Value>, state: &mut WorkbenchState, raw_diag: Option<&Value>) {
    let (health, threads, events) =
        format_stack_health(raw_diag, &state.stack_last_dump, state.stack_pane, state.stack_thread_cursor, state.stack_event_cursor);
    state.stack_thread_cursor = health["threadCursor"].as_u64().unwrap_or(0) as usize;
    state.stack_event_cursor = health["eventCursor"].as_u64().unwrap_or(0) as usize;
    if state.active_tab == "stack" {
        let primary = if state.stack_pane == 0 {
            threads.get(state.stack_thread_cursor).map(probe_stack_thread_row)
        } else {
            events.get(state.stack_event_cursor).map(probe_stack_event_row)
        };
        let fallback = if state.stack_pane == 0 {
            events.get(state.stack_event_cursor).map(probe_stack_event_row)
        } else {
            threads.get(state.stack_thread_cursor).map(probe_stack_thread_row)
        };
        state.probe = primary.or(fallback);
    }
    doc.insert("stackHealth".into(), health);
    doc.insert("stackThreads".into(), Value::Array(threads));
    doc.insert("stackEvents".into(), Value::Array(events));
}

fn probe_stack_thread_row(row: &Value) -> ObjectProbe {
    let name = row["name"].as_str().unwrap_or("thread");
    let tid = row["tid"].as_u64().unwrap_or(0);
    ObjectProbe {
        kind: "stack_thread".into(),
        title: format!("{name} (#{tid})"),
        addr: tid as u32,
        addr_hex: format!("#{tid}"),
        summary: format!("{} · {}", row["role"].as_str().unwrap_or(""), row["phase"].as_str().unwrap_or("")),
        details: vec![
            ("Status".into(), row["badge"].as_str().unwrap_or("OK").into()),
            ("Phase".into(), row["phase"].as_str().unwrap_or("").into()),
            ("In Phase".into(), row["ageText"].as_str().unwrap_or("-").into()),
            ("OS / Wchan".into(), row["osWchanText"].as_str().unwrap_or("-").into()),
            ("Transitions".into(), row["transitionsText"].as_str().unwrap_or("0").into()),
        ],
        ..ObjectProbe::default()
    }
}

/// Builds a Context Inspector probe for a selected Stack Health OS thread row.
pub fn probe_stack_thread_at(doc: &Value, index: usize) -> Option<ObjectProbe> {
    doc.get("stackThreads")?.as_array()?.get(index).map(probe_stack_thread_row)
}

fn probe_stack_event_row(row: &Value) -> ObjectProbe {
    let seq = row["seq"].as_u64().unwrap_or(0);
    ObjectProbe {
        kind: "stack_event".into(),
        title: format!("Flight Event #{seq}"),
        addr: seq as u32,
        addr_hex: format!("#{seq}"),
        summary: format!("{} · {}", row["sub"].as_str().unwrap_or(""), row["kind"].as_str().unwrap_or("")),
        details: vec![
            ("Delta".into(), row["deltaText"].as_str().unwrap_or("").into()),
            ("Level".into(), row["level"].as_str().unwrap_or("INFO").into()),
            ("Thread".into(), row["tidText"].as_str().unwrap_or("#0").into()),
            ("Args".into(), format!("{}, {}", row["argA"].as_u64().unwrap_or(0), row["argB"].as_u64().unwrap_or(0))),
            ("Message".into(), row["msg"].as_str().unwrap_or("").into()),
        ],
        ..ObjectProbe::default()
    }
}

/// Builds a Context Inspector probe for a selected Flight Recorder event row.
pub fn probe_stack_event_at(doc: &Value, index: usize) -> Option<ObjectProbe> {
    doc.get("stackEvents")?.as_array()?.get(index).map(probe_stack_event_row)
}
